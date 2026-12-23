package transcript

import (
	"bytes"
	"encoding/json"
	"os"
	"time"
)

// Cache es el estado de la caché de prompt de una sesión, según la última respuesta de Claude. Se manda a la app con
// la hora y la duración en vez del tiempo que falta: así la app cuenta hacia atrás sola, sin pedirle nada al servidor.
type Cache struct {
	Tokens int   `json:"tokens"` // lo que hay cargado: lo leído de la caché más lo que se escribió en esa respuesta
	TTL    int   `json:"ttl"`    // segundos que dura la caché desde la última respuesta (300 o 3600)
	At     int64 `json:"at"`     // milisegundos Unix de esa respuesta
}

// ttlPorDefecto es el plazo corto: si no se encuentra qué duración se pidió, se asume el peor caso para no prometer de más.
const ttlPorDefecto = 300

// cacheTail es cuánto del final del transcript se mira. Alcanza para varias respuestas; el archivo puede pesar varios MB.
const cacheTail = 400_000

type usageLine struct {
	Timestamp string `json:"timestamp"`
	Message   struct {
		Usage *struct {
			Read     int `json:"cache_read_input_tokens"`
			Creation int `json:"cache_creation_input_tokens"`
			Detail   struct {
				H1 int `json:"ephemeral_1h_input_tokens"`
				M5 int `json:"ephemeral_5m_input_tokens"`
			} `json:"cache_creation"`
		} `json:"usage"`
	} `json:"message"`
}

// ReadCache lee del final del transcript la última respuesta con uso de caché. La duración sale de la respuesta más
// reciente que haya escrito en la caché (una que solo lee no dice cuál se pidió, y cada lectura renueva el plazo).
func ReadCache(path string) *Cache {
	f, err := os.Open(path)
	if err != nil {
		return nil
	}
	defer f.Close()
	st, err := f.Stat()
	if err != nil {
		return nil
	}
	off := st.Size() - cacheTail
	if off < 0 {
		off = 0
	}
	buf := make([]byte, st.Size()-off)
	n, _ := f.ReadAt(buf, off)
	lines := bytes.Split(buf[:n], []byte("\n"))

	var info *Cache
	ttl := 0
	for i := len(lines) - 1; i >= 0; i-- {
		if !bytes.Contains(lines[i], []byte(`"cache_read_input_tokens"`)) {
			continue
		}
		var l usageLine
		if json.Unmarshal(lines[i], &l) != nil || l.Message.Usage == nil {
			continue
		}
		u := l.Message.Usage
		t, err := time.Parse(time.RFC3339Nano, l.Timestamp)
		if err != nil {
			continue
		}
		if info == nil {
			info = &Cache{Tokens: u.Read + u.Creation, At: t.UnixMilli()}
		}
		switch {
		case u.Detail.H1 > 0:
			ttl = 3600
		case u.Detail.M5 > 0 || u.Creation > 0:
			ttl = 300
		}
		if ttl != 0 {
			break
		}
	}
	if info == nil {
		return nil
	}
	if ttl == 0 {
		ttl = ttlPorDefecto
	}
	info.TTL = ttl
	return info
}
