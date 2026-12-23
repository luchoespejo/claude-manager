//go:build linux || windows

package app

import (
	"fmt"
	"github.com/luchoespejo/claude-manager/internal/service"
	"github.com/luchoespejo/claude-manager/internal/window"
	"log"
	"os"
	"sync"
	"time"

	"fyne.io/systray"
)

func (a *App) trayReady() {
	if icon, err := trayIcon(); err == nil {
		systray.SetIcon(icon)
	}
	systray.SetTitle("Claude Manager")
	status := systray.AddMenuItem("Iniciando…", "")
	status.Disable()
	open := systray.AddMenuItem("Abrir Claude Manager", "Abre la ventana, o la trae al frente si ya está abierta")
	old := systray.AddMenuItem("Abrir la ventana anterior", "La de antes, mientras se prueba la nueva")
	if window.NativaPath() == "" {
		old.Hide()
	}
	refreshPCs := a.trayPCs()
	systray.AddSeparator()
	auto := systray.AddMenuItemCheckbox("Iniciar con el sistema", "Arranca con tu sesión", service.AutostartEnabled())
	restart := systray.AddMenuItem("Reiniciar el servidor", "Corta las terminales y las reabre solas; cada claude retoma su conversación")
	systray.AddSeparator()
	quit := systray.AddMenuItem("Salir (cierra todas las sesiones)", "Apaga el servidor: las terminales y los workers se cortan")
	systray.SetOnTapped(a.openFromTray)

	refresh := func() {
		txt, tip := a.trayStatus()
		status.SetTitle(txt)
		systray.SetTooltip(tip)
		refreshPCs()
	}
	refresh()
	tick := time.NewTicker(5 * time.Second)
	go func() {
		for {
			select {
			case <-tick.C:
				refresh()
			case <-open.ClickedCh:
				a.openFromTray()
			case <-old.ClickedCh:
				a.openOldFromTray()
			case <-auto.ClickedCh:
				if err := service.SetAutostart(!service.AutostartEnabled(), a.Port); err != nil {
					log.Printf("bandeja: inicio automático: %v", err)
				}
				if service.AutostartEnabled() {
					auto.Check()
				} else {
					auto.Uncheck()
				}
			case <-restart.ClickedCh:
				go a.restartServer()
			case <-quit.ClickedCh:
				a.stopAll("se cerró el servidor desde la bandeja")
				time.Sleep(2500 * time.Millisecond)
				os.Exit(0)
			}
		}
	}()
}

// trayMaxPCs: cuántas PCs entran en el menú. El menú de la bandeja no se puede rearmar en Linux, así que se crean los lugares de
// antemano (ocultos) y se muestran los que hacen falta. Más de cuatro PCs se manejan desde Ajustes.
const trayMaxPCs = 4

// trayPCs agrega «Conectar a <PC>» por cada PC de Ajustes → Otras PCs, para entrar a otra máquina sin abrir la ventana de esta.
// Devuelve la función que lo pone al día con la lista guardada (la llama el mismo tick que actualiza el estado).
func (a *App) trayPCs() func() {
	var mu sync.Mutex
	nombres := make([]string, trayMaxPCs) // qué PC muestra cada lugar ahora
	items := make([]*systray.MenuItem, trayMaxPCs)
	for i := range items {
		it := systray.AddMenuItem("", "Abre el Claude Manager de esa PC en una ventana aparte (por SSH)")
		it.Hide()
		items[i] = it
		go func(i int) {
			for range it.ClickedCh {
				mu.Lock()
				name := nombres[i]
				mu.Unlock()
				if name == "" {
					continue
				}
				it.SetTitle("Conectando a " + name + "…")
				it.Disable()
				go func() {
					open := openRemoto
					if window.NativaPath() != "" {
						open = openRemotoNativa
					}
					if err := a.abrirRemoto(name, open); err != nil {
						log.Printf("bandeja: conectar a %s: %v", name, err)
					}
				}()
			}
		}(i)
	}
	return func() {
		pcs, err := a.remotos().List()
		if err != nil {
			log.Printf("bandeja: otras PCs: %v", err)
			return
		}
		abiertas := a.remotosAbiertos()
		mu.Lock()
		defer mu.Unlock()
		for i, it := range items {
			if i >= len(pcs) {
				nombres[i] = ""
				it.Hide()
				continue
			}
			name := pcs[i].Name
			nombres[i] = name
			if abiertas[name] {
				it.SetTitle(name + " · conectada")
				it.Disable()
			} else {
				it.SetTitle("Conectar a " + name)
				it.Enable()
			}
			it.Show()
		}
	}
}

func (a *App) openFromTray() { window.OpenLocal(a.Runtime, a.Port, localURL(a.Port, a.Token)) }

func (a *App) openOldFromTray() { window.Open(a.Runtime, localURL(a.Port, a.Token)) }

// trayStatus resume lo que está pasando: sesiones abiertas, las que esperan algo tuyo y workers en curso.
func (a *App) trayStatus() (menu, tooltip string) {
	live, wait := 0, 0
	for _, s := range a.State.view().Sessions {
		if !s.Alive {
			continue
		}
		live++
		if s.State == "attention" {
			wait++
		}
	}
	workers := 0
	for _, j := range a.Orch.View() {
		if j.Status == "running" || j.Status == "waiting" {
			workers++
		}
		if len(j.Pending) > 0 {
			wait++
		}
	}
	menu = fmt.Sprintf("%d %s", live, plural(live, "sesión abierta", "sesiones abiertas"))
	if workers > 0 {
		menu += fmt.Sprintf(" · %d %s", workers, plural(workers, "worker", "workers"))
	}
	if wait > 0 {
		menu += fmt.Sprintf(" · %d te %s", wait, plural(wait, "espera", "esperan"))
	}
	return menu, "Claude Manager · " + menu
}

func plural(n int, one, many string) string {
	if n == 1 {
		return one
	}
	return many
}
