package app

import (
	"net"
	"time"
)

// listenRetry abre el puerto y, si está ocupado, reintenta unos segundos. En Windows un reinicio no puede reemplazar el
// proceso en su lugar: lanza el nuevo y el viejo sale unos instantes después, así que el nuevo suele encontrar el puerto
// todavía tomado. Si de verdad lo tiene otra instancia, falla igual al cumplirse el plazo.
func listenRetry(addr string, wait time.Duration) (net.Listener, error) {
	end := time.Now().Add(wait)
	for {
		ln, err := net.Listen("tcp", addr)
		if err == nil || time.Now().After(end) {
			return ln, err
		}
		time.Sleep(200 * time.Millisecond)
	}
}
