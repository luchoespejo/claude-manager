package dictation

import (
	"context"
	"encoding/json"
	"errors"
	"io/fs"
	"net/http"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"sync"
	"time"
)

// Modelos locales: como en Orca, se eligen de un catálogo y se descargan desde la app. Los baja el propio faster-whisper
// (download_model) a la carpeta de modelos de whisper-local, con el mismo formato de caché de Hugging Face que usa
// WhisperModel(download_root=…): así un modelo bajado desde acá lo encuentra el worker sin configurar nada más.

// Model es una entrada del catálogo. ID es el nombre que entiende faster-whisper; Repo, de dónde lo baja.
type Model struct {
	ID, Label, Repo, Note string
}

// Catalog son los modelos que se ofrecen. Los nombres y repos salen de faster_whisper.utils._MODELS.
var Catalog = []Model{
	{"small", "Whisper Small", "Systran/faster-whisper-small", "Liviano y rápido; comete más errores."},
	{"large-v3-turbo", "Whisper Large v3 Turbo", "mobiuslabsgmbh/faster-whisper-large-v3-turbo",
		"Recomendado para dictar: casi la precisión de Large v3 con 4 capas de decodificador en vez de 32, mucho más rápido."},
	{"large-v3", "Whisper Large v3", "Systran/faster-whisper-large-v3", "El más preciso y el más lento en CPU."},
}

// downloadFiles son los archivos que baja download_model (sus allow_patterns): con eso se calcula el tamaño a bajar.
var downloadFiles = []string{"config.json", "preprocessor_config.json", "model.bin", "tokenizer.json", "vocabulary."}

func findModel(id string) *Model {
	for i := range Catalog {
		if Catalog[i].ID == id {
			return &Catalog[i]
		}
	}
	return nil
}

// ModelView es lo que ve la pantalla de un modelo.
type ModelView struct {
	ID          string `json:"id"`
	Label       string `json:"label"`
	Note        string `json:"note"`
	Size        int64  `json:"size"`   // bytes a bajar según Hugging Face (0 si no se pudo saber)
	OnDisk      int64  `json:"onDisk"` // bytes ya en disco
	Downloaded  bool   `json:"downloaded"`
	Downloading bool   `json:"downloading"`
	Error       string `json:"error,omitempty"`
}

// cacheDir es la carpeta de un repo dentro de la caché de Hugging Face: models--org--nombre.
func (t *Transcriber) cacheDir(m *Model) string {
	return filepath.Join(t.models, "models--"+strings.ReplaceAll(m.Repo, "/", "--"))
}

// downloaded: hay un snapshot con model.bin. Es lo que deja download_model al terminar. Se usa Stat, que sigue el enlace: un
// model.bin que apunta a un blob borrado no cuenta.
func (t *Transcriber) downloaded(m *Model) bool {
	got, _ := filepath.Glob(filepath.Join(t.cacheDir(m), "snapshots", "*", "model.bin"))
	for _, p := range got {
		if st, err := os.Stat(p); err == nil && st.Mode().IsRegular() {
			return true
		}
	}
	return false
}

// files devuelve los archivos reales de un modelo, con los enlaces resueltos y sin repetir. huggingface_hub guarda los
// archivos grandes en una carpeta compartida (models/blobs) y desde la del modelo solo enlaza: sin seguir los enlaces, un
// modelo de 460 MB pesaría 2 MB y borrarlo no liberaría nada.
func files(dir string) map[string]int64 {
	out := map[string]int64{}
	filepath.WalkDir(dir, func(p string, d fs.DirEntry, err error) error {
		if err != nil || d.IsDir() {
			return nil
		}
		real, err := filepath.EvalSymlinks(p)
		if err != nil {
			return nil // enlace roto
		}
		if st, err := os.Stat(real); err == nil && st.Mode().IsRegular() {
			out[real] = st.Size()
		}
		return nil
	})
	return out
}

func dirSize(dir string) int64 {
	var n int64
	for _, sz := range files(dir) {
		n += sz
	}
	return n
}

// dl es el estado de las descargas en curso y el último error de cada modelo.
type dl struct {
	mu      sync.Mutex
	running map[string]bool
	errs    map[string]string
	sizes   map[string]int64
}

var hfClient = &http.Client{Timeout: 8 * time.Second}

// hfSize pregunta a Hugging Face cuánto pesan los archivos que se van a bajar. Se recuerda: no cambia.
func (t *Transcriber) hfSize(ctx context.Context, m *Model) int64 {
	t.dl.mu.Lock()
	n, ok := t.dl.sizes[m.ID]
	t.dl.mu.Unlock()
	if ok {
		return n
	}
	req, _ := http.NewRequestWithContext(ctx, "GET", "https://huggingface.co/api/models/"+m.Repo+"?blobs=true", nil)
	res, err := hfClient.Do(req)
	if err != nil {
		return 0
	}
	defer res.Body.Close()
	var info struct {
		Siblings []struct {
			Name string `json:"rfilename"`
			Size int64  `json:"size"`
		} `json:"siblings"`
	}
	if res.StatusCode != 200 || json.NewDecoder(res.Body).Decode(&info) != nil {
		return 0
	}
	for _, s := range info.Siblings {
		for _, f := range downloadFiles {
			if s.Name == f || strings.HasSuffix(f, ".") && strings.HasPrefix(s.Name, f) {
				n += s.Size
			}
		}
	}
	t.dl.mu.Lock()
	t.dl.sizes[m.ID] = n
	t.dl.mu.Unlock()
	return n
}

// Models es el catálogo con el estado de cada modelo en esta PC.
func (t *Transcriber) Models(ctx context.Context) []ModelView {
	out := make([]ModelView, len(Catalog))
	var wg sync.WaitGroup
	for i := range Catalog {
		m := &Catalog[i]
		t.dl.mu.Lock()
		out[i] = ModelView{ID: m.ID, Label: m.Label, Note: m.Note, Downloading: t.dl.running[m.ID], Error: t.dl.errs[m.ID]}
		t.dl.mu.Unlock()
		out[i].Downloaded = !out[i].Downloading && t.downloaded(m)
		out[i].OnDisk = dirSize(t.cacheDir(m))
		wg.Add(1)
		go func(v *ModelView) { defer wg.Done(); v.Size = t.hfSize(ctx, m) }(&out[i])
	}
	wg.Wait()
	return out
}

// ErrBusy: el modelo se está bajando.
var ErrBusy = errors.New("el modelo se está descargando")

// Download empieza a bajar un modelo en segundo plano. Hace falta el entorno de whisper-local: es su faster-whisper el que baja.
func (t *Transcriber) Download(id string) error {
	m := findModel(id)
	if m == nil {
		return errors.New("modelo desconocido")
	}
	if !t.Available() {
		return errors.New("falta el entorno de whisper-local (faster-whisper) en esta PC")
	}
	t.dl.mu.Lock()
	if t.dl.running[id] {
		t.dl.mu.Unlock()
		return ErrBusy
	}
	t.dl.running[id] = true
	delete(t.dl.errs, id)
	t.dl.mu.Unlock()
	go func() {
		// El nombre va como argumento, no dentro del código: es uno del catálogo, pero así nunca se arma Python con texto de afuera.
		cmd := exec.Command(t.py, "-c", "import sys; from faster_whisper.utils import download_model; download_model(sys.argv[1], cache_dir=sys.argv[2])", m.ID, t.models)
		out, err := cmd.CombinedOutput()
		t.dl.mu.Lock()
		delete(t.dl.running, id)
		if err != nil {
			msg := strings.TrimSpace(string(out))
			if i := strings.LastIndex(msg, "\n"); i >= 0 {
				msg = msg[i+1:] // la última línea de un traceback es la que dice qué pasó
			}
			if msg == "" {
				msg = err.Error()
			}
			t.dl.errs[id] = "no se pudo descargar: " + msg
		}
		t.dl.mu.Unlock()
		if t.onChange != nil {
			t.onChange()
		}
	}()
	return nil
}

// DeleteModel borra un modelo del disco. El que está en uso no se borra: el dictado dejaría de andar sin aviso.
func (t *Transcriber) DeleteModel(id, inUse string) error {
	m := findModel(id)
	if m == nil {
		return errors.New("modelo desconocido")
	}
	if id == inUse {
		return errors.New("es el modelo elegido: elegí otro antes de borrarlo")
	}
	t.dl.mu.Lock()
	busy := t.dl.running[id]
	t.dl.mu.Unlock()
	if busy {
		return ErrBusy
	}
	t.mu.Lock()
	if t.model == id {
		t.stopLocked() // el worker lo tiene cargado (quedó de antes de cambiar de modelo)
	}
	t.mu.Unlock()
	dir := t.cacheDir(m)
	repo := filepath.Base(dir)
	for p := range files(dir) {
		if !strings.HasPrefix(p, dir+string(filepath.Separator)) {
			if err := t.dropShared(p, repo); err != nil {
				return err
			}
		}
	}
	os.RemoveAll(filepath.Join(t.models, ".locks", repo))
	return os.RemoveAll(dir)
}

// dropShared suelta un blob compartido de la caché de Hugging Face. Su archivo .refs dice qué modelos lo usan: se saca este y,
// si no queda ninguno, se borra el blob. Nunca se borra algo fuera de la carpeta de modelos ni algo que otro modelo usa.
func (t *Transcriber) dropShared(blob, repo string) error {
	root, err := filepath.EvalSymlinks(t.models)
	if err != nil || !strings.HasPrefix(blob, root+string(filepath.Separator)) {
		return nil
	}
	refs := blob + ".refs"
	b, _ := os.ReadFile(refs)
	var keep []string
	for _, ln := range strings.Split(strings.TrimSpace(string(b)), "\n") {
		if ln != "" && !strings.HasPrefix(ln, repo+"/") {
			keep = append(keep, ln)
		}
	}
	if len(keep) > 0 {
		return os.WriteFile(refs, []byte(strings.Join(keep, "\n")+"\n"), 0o644)
	}
	os.Remove(refs)
	os.Remove(blob + ".lock")
	return os.Remove(blob)
}
