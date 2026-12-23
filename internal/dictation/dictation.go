// Package dictation transcribe audio con Whisper local.
//
// faster-whisper vive en OTRO entorno (el de whisper-local), así que se corre un worker aparte que mantiene el modelo
// cargado (large-v3 tarda varios segundos en cargar) y se apaga solo tras un rato sin uso para no ocupar ~3 GB de RAM.
// El audio no se guarda: vive lo que dura la transcripción.
package dictation

import (
	"bufio"
	"context"
	_ "embed"
	"encoding/json"
	"errors"
	"io"
	"os"
	"os/exec"
	"path/filepath"
	"runtime"
	"sync"
	"sync/atomic"
	"time"
)

//go:embed whisper_worker.py
var whisperWorker []byte

const (
	idleTimeout = 10 * time.Minute
	// MaxAudio es el tope de un audio que se acepta transcribir.
	MaxAudio = 25 << 20
)

// Transcriber lleva el worker de Whisper: lo arranca, lo reutiliza y lo apaga solo.
type Transcriber struct {
	wpid   atomic.Int32 // pid del worker (0 si está apagado): se lee sin tomar `mu`, que puede estar tomado minutos transcribiendo
	mu     sync.Mutex   // un audio por vez: el worker es secuencial
	dir    string
	py     string
	models string
	cmd    *exec.Cmd
	in     io.WriteCloser
	out    *bufio.Reader
	seq    int
	idle   *time.Timer
	// model y lang son con los que arrancó el worker vivo: si la configuración cambia, se reinicia con los nuevos.
	model, lang string
	secrets     string // carpeta de la key de Groq (~/privado/voz)
	onChange    func() // avisa a la pantalla que cambió el estado de una descarga
	dl          dl
}

// New arma un Transcriber que deja el script del worker en dir (el runtime de la instancia). onChange avisa cuando termina
// una descarga de modelo (puede ser nil).
func New(runtimeDir string, onChange func()) *Transcriber {
	home, _ := os.UserHomeDir()
	base := filepath.Join(home, "code", "personal", "local", "whisper-local")
	t := &Transcriber{dir: runtimeDir, py: os.Getenv("CPM_WHISPER_PY"), models: os.Getenv("CPM_WHISPER_MODELS"),
		secrets: os.Getenv("CPM_VOZ_SECRETS"), onChange: onChange,
		dl: dl{running: map[string]bool{}, errs: map[string]string{}, sizes: map[string]int64{}}}
	if t.secrets == "" {
		t.secrets = filepath.Join(home, "privado", "voz")
	}
	if t.py == "" {
		t.py = filepath.Join(base, ".venv", "bin", "python")
		if runtime.GOOS == "windows" {
			t.py = filepath.Join(base, ".venv", "Scripts", "python.exe")
		}
	}
	if t.models == "" {
		t.models = filepath.Join(base, "models")
	}
	return t
}

// Available dice si hay un Python con faster-whisper donde se espera.
func (t *Transcriber) Available() bool {
	st, err := os.Stat(t.py)
	return err == nil && !st.IsDir()
}

// readLine lee una línea del worker o corta si tarda más de lo razonable.
func (t *Transcriber) readLine(limit time.Duration) (string, error) {
	type res struct {
		s   string
		err error
	}
	ch := make(chan res, 1)
	go func(r *bufio.Reader) { s, err := r.ReadString('\n'); ch <- res{s, err} }(t.out)
	select {
	case r := <-ch:
		return r.s, r.err
	case <-time.After(limit):
		return "", errors.New("el worker de Whisper no contestó a tiempo")
	}
}

func (t *Transcriber) stopLocked() {
	if t.idle != nil {
		t.idle.Stop()
	}
	if t.cmd != nil && t.cmd.Process != nil {
		t.cmd.Process.Kill()
		go t.cmd.Wait()
	}
	t.cmd, t.in, t.out = nil, nil, nil
	t.model, t.lang = "", ""
	t.wpid.Store(0)
}

func (t *Transcriber) startLocked(model, lang string) error {
	script := filepath.Join(t.dir, "whisper_worker.py")
	if err := os.WriteFile(script, whisperWorker, 0o600); err != nil {
		return err
	}
	cmd := exec.Command(t.py, script)
	cmd.Env = append(os.Environ(), "CPM_WHISPER_MODELS="+t.models, "CPM_WHISPER_MODEL="+model, "CPM_WHISPER_LANG="+lang)
	in, err := cmd.StdinPipe()
	if err != nil {
		return err
	}
	out, err := cmd.StdoutPipe()
	if err != nil {
		return err
	}
	if err := cmd.Start(); err != nil {
		return err
	}
	t.cmd, t.in, t.out = cmd, in, bufio.NewReader(out)
	t.model, t.lang = model, lang
	t.wpid.Store(int32(cmd.Process.Pid))
	line, err := t.readLine(180 * time.Second)
	var ready struct {
		Ready bool `json:"ready"`
	}
	if err != nil || json.Unmarshal([]byte(line), &ready) != nil || !ready.Ready {
		t.stopLocked()
		return errors.New("el worker de Whisper no arrancó")
	}
	return nil
}

func (t *Transcriber) armIdleLocked() {
	if t.idle != nil {
		t.idle.Stop()
	}
	t.idle = time.AfterFunc(idleTimeout, func() { t.mu.Lock(); t.stopLocked(); t.mu.Unlock() })
}

// ensureLocked deja el worker vivo con este modelo e idioma: lo arranca, o lo reinicia si estaba con otros.
func (t *Transcriber) ensureLocked(model, lang string) error {
	if t.cmd != nil && (t.model != model || t.lang != lang) {
		t.stopLocked()
	}
	if t.cmd == nil {
		return t.startLocked(model, lang)
	}
	return nil
}

// localReady dice si se puede transcribir en esta PC con ese modelo: hay faster-whisper y el modelo está bajado (el worker
// lo bajaría solo, pero en medio de un dictado serían minutos sin respuesta).
func (t *Transcriber) localReady(model string) bool {
	m := findModel(model)
	return t.Available() && m != nil && t.downloaded(m)
}

// Warm carga el modelo local YA (se llama cuando empieza la grabación): al terminar de hablar ya está listo. Con Groq no hace
// falta, salvo que el local sea el respaldo.
func (t *Transcriber) Warm(c Config) {
	if c.Provider == "groq" && (t.HasGroqKey() || !c.Fallback) {
		return
	}
	if !t.localReady(c.Model) {
		return
	}
	t.mu.Lock()
	defer t.mu.Unlock()
	if err := t.ensureLocked(c.Model, c.Lang); err != nil {
		t.stopLocked()
	}
	t.armIdleLocked()
}

// Transcribe pasa el audio por el proveedor elegido y devuelve el texto. Con Groq, si falla y Fallback está prendido, prueba
// con el modelo local; el error que se devuelve dice qué falló en cada uno.
func (t *Transcriber) Transcribe(ctx context.Context, path string, c Config) (string, error) {
	if c.Provider != "groq" {
		if !t.localReady(c.Model) {
			return "", errors.New("el modelo local " + c.Model + " no está descargado o falta whisper-local: revisalo en Ajustes › Voz")
		}
		return t.transcribeLocal(path, c)
	}
	text, err := t.transcribeGroq(ctx, path, c)
	if err == nil || !c.Fallback || !t.localReady(c.Model) {
		return text, err
	}
	text, lerr := t.transcribeLocal(path, c)
	if lerr != nil {
		return "", errors.New(err.Error() + "; y el modelo local también falló: " + lerr.Error())
	}
	return text, nil
}

func (t *Transcriber) transcribeLocal(path string, c Config) (string, error) {
	t.mu.Lock()
	defer t.mu.Unlock()
	if t.idle != nil {
		t.idle.Stop()
	}
	defer t.armIdleLocked()
	if err := t.ensureLocked(c.Model, c.Lang); err != nil {
		return "", err
	}
	t.seq++
	req, _ := json.Marshal(map[string]any{"id": t.seq, "path": path})
	if _, err := t.in.Write(append(req, '\n')); err != nil {
		t.stopLocked() // worker en mal estado: la próxima vez arranca de cero
		return "", err
	}
	line, err := t.readLine(300 * time.Second)
	if err != nil {
		t.stopLocked()
		return "", err
	}
	var res struct {
		Text  string `json:"text"`
		Error string `json:"error"`
	}
	if json.Unmarshal([]byte(line), &res) != nil {
		t.stopLocked()
		return "", errors.New("respuesta ilegible del worker de Whisper")
	}
	if res.Error != "" {
		return "", errors.New(res.Error)
	}
	return res.Text, nil
}

// Pid es el del worker, o 0 si está apagado. No toma el candado: puede estar tomado minutos transcribiendo.
func (t *Transcriber) Pid() int { return int(t.wpid.Load()) }
