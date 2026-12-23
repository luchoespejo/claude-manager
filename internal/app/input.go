package app

import (
	"errors"
	"fmt"
	"io"
	"net/http"
	"os"
	"path/filepath"
	"strings"

	"github.com/luchoespejo/claude-manager/internal/attach"
	"github.com/luchoespejo/claude-manager/internal/dictation"
)

// Entrada que el navegador no puede resolver solo: dictado por voz (Whisper local) e imágenes o archivos adjuntos.
// La lógica vive en internal/dictation e internal/attach; acá quedan los handlers.

func (a *App) apiTranscribeWarm(w http.ResponseWriter, r *http.Request) {
	go a.Voice.Warm(a.Settings.Get().Voice)
	w.WriteHeader(http.StatusNoContent)
}

// apiTranscribe transcribe con el proveedor de Ajustes › Voz (local o Groq). Lo usan la PC y el celular.
func (a *App) apiTranscribe(w http.ResponseWriter, r *http.Request) {
	data, err := io.ReadAll(http.MaxBytesReader(w, r.Body, dictation.MaxAudio))
	if err != nil || len(data) == 0 {
		httpErr(w, errors.New("audio vacío o demasiado grande"), http.StatusBadRequest)
		return
	}
	ct := r.Header.Get("Content-Type")
	ext := ".webm"
	switch {
	case strings.Contains(ct, "mp4"):
		ext = ".mp4"
	case strings.Contains(ct, "ogg"):
		ext = ".ogg"
	case strings.Contains(ct, "wav"):
		ext = ".wav"
	}
	tmp := filepath.Join(a.Runtime, "dictado-"+newID()[:8]+ext)
	if err := os.WriteFile(tmp, data, 0o600); err != nil {
		httpErr(w, err, http.StatusInternalServerError)
		return
	}
	defer os.Remove(tmp) // el audio no se guarda: solo vive lo que dura la transcripción
	text, err := a.Voice.Transcribe(r.Context(), tmp, a.Settings.Get().Voice)
	if err != nil {
		httpErr(w, err, http.StatusBadGateway)
		return
	}
	writeJSON(w, map[string]string{"text": text})
}

func (a *App) apiPasteImage(w http.ResponseWriter, r *http.Request) {
	if a.State.session(r.PathValue("id")) == nil {
		httpErr(w, errors.New("esa sesión ya no existe"), http.StatusNotFound)
		return
	}
	data, err := io.ReadAll(http.MaxBytesReader(w, r.Body, 20<<20))
	if err != nil {
		httpErr(w, errors.New("imagen demasiado grande"), http.StatusRequestEntityTooLarge)
		return
	}
	ext := attach.ImageExt(data)
	if ext == "" {
		httpErr(w, errors.New("no es una imagen PNG, JPG, GIF o WebP"), http.StatusUnsupportedMediaType)
		return
	}
	dir, err := attach.Dir(a.Runtime)
	if err != nil {
		httpErr(w, err, http.StatusInternalServerError)
		return
	}
	path := filepath.Join(dir, fmt.Sprintf("img-%s%s", newID()[:8], ext))
	if err := os.WriteFile(path, data, 0o600); err != nil {
		httpErr(w, err, http.StatusInternalServerError)
		return
	}
	writeJSON(w, map[string]string{"path": path})
}

// apiAttachFile recibe un archivo del celular (el cuerpo es el archivo; el nombre va en ?name=) y lo deja en la carpeta de
// lo pegado. Devuelve la ruta: es lo que se escribe en el chat, y Claude abre el archivo desde ahí.
func (a *App) apiAttachFile(w http.ResponseWriter, r *http.Request) {
	if a.State.session(r.PathValue("id")) == nil {
		httpErr(w, errors.New("esa sesión ya no existe"), http.StatusNotFound)
		return
	}
	name := attach.Name(r.URL.Query().Get("name"))
	if name == "" {
		httpErr(w, errors.New("ese tipo de archivo no se puede adjuntar (sí: PDF, texto, CSV, JSON, XML, YAML, SQL, HTML, Word, Excel, PowerPoint)"), http.StatusUnsupportedMediaType)
		return
	}
	data, err := io.ReadAll(http.MaxBytesReader(w, r.Body, attach.MaxAttach))
	if err != nil {
		httpErr(w, errors.New("archivo demasiado grande (máximo 15 MB)"), http.StatusRequestEntityTooLarge)
		return
	}
	if len(data) == 0 {
		httpErr(w, errors.New("el archivo está vacío"), http.StatusBadRequest)
		return
	}
	if !attach.ContentOK(filepath.Ext(name), data) {
		httpErr(w, errors.New("el contenido no coincide con el tipo de archivo"), http.StatusUnsupportedMediaType)
		return
	}
	dir, err := attach.Dir(a.Runtime)
	if err != nil {
		httpErr(w, err, http.StatusInternalServerError)
		return
	}
	path := filepath.Join(dir, newID()[:8]+"-"+name)
	if err := os.WriteFile(path, data, 0o600); err != nil {
		httpErr(w, err, http.StatusInternalServerError)
		return
	}
	writeJSON(w, map[string]string{"path": path})
}
