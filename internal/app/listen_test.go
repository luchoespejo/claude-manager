package app

import (
	"net"
	"testing"
	"time"
)

func TestListenRetryEsperaQueSeLibere(t *testing.T) {
	busy, err := net.Listen("tcp", "127.0.0.1:0")
	if err != nil {
		t.Fatal(err)
	}
	addr := busy.Addr().String()
	go func() { time.Sleep(500 * time.Millisecond); busy.Close() }()
	ln, err := listenRetry(addr, 5*time.Second)
	if err != nil {
		t.Fatalf("debía tomar el puerto al liberarse: %v", err)
	}
	ln.Close()
}

func TestListenRetryFallaSiSigueOcupado(t *testing.T) {
	busy, _ := net.Listen("tcp", "127.0.0.1:0")
	defer busy.Close()
	if _, err := listenRetry(busy.Addr().String(), 400*time.Millisecond); err == nil {
		t.Fatal("con el puerto tomado tenía que fallar")
	}
}
