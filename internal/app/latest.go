package app

import (
	"context"
	"encoding/json"
	"errors"
	"io"
	"net/http"
	"regexp"
	"sync"
	"time"
)

const (
	releasesURL  = "https://api.github.com/repos/luchoespejo/claude-manager/releases/latest"
	latestFresh  = 12 * time.Hour
	latestRetry  = time.Hour // sin internet no se insiste en cada pedido
	latestWithin = 5 * time.Second
)

// stable: solo un número de versión limpio. Lo que contesta internet termina escrito en la interfaz.
var stable = regexp.MustCompile(`^v\d+\.\d+\.\d+$`)

// latestRelease recuerda cuál es la última versión publicada. Se pregunta recién cuando una ventana o el celular lo piden, y no
// manda nada de esta PC: es la misma consulta que abrir la página de descargas.
type latestRelease struct {
	mu   sync.Mutex
	tag  string
	next time.Time
}

func (l *latestRelease) get(ctx context.Context, url string) string {
	l.mu.Lock()
	defer l.mu.Unlock()
	if time.Now().Before(l.next) {
		return l.tag
	}
	tag, err := fetchLatest(ctx, url)
	if err != nil {
		l.next = time.Now().Add(latestRetry) // queda lo último que se supo
		return l.tag
	}
	l.tag, l.next = tag, time.Now().Add(latestFresh)
	return l.tag
}

func fetchLatest(ctx context.Context, url string) (string, error) {
	ctx, cancel := context.WithTimeout(ctx, latestWithin)
	defer cancel()
	req, err := http.NewRequestWithContext(ctx, http.MethodGet, url, nil)
	if err != nil {
		return "", err
	}
	req.Header.Set("Accept", "application/vnd.github+json")
	req.Header.Set("User-Agent", "claude-manager")
	res, err := http.DefaultClient.Do(req)
	if err != nil {
		return "", err
	}
	defer res.Body.Close()
	var out struct {
		Tag string `json:"tag_name"`
	}
	if res.StatusCode != http.StatusOK {
		return "", errors.New(res.Status)
	}
	if err := json.NewDecoder(io.LimitReader(res.Body, 1<<20)).Decode(&out); err != nil {
		return "", err
	}
	if !stable.MatchString(out.Tag) {
		return "", errors.ErrUnsupported // no llega a nadie: quien llama se queda con lo que sabía
	}
	return out.Tag, nil
}
