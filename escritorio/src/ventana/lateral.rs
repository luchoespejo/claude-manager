//! El panel de la derecha y el visor, vistos desde la ventana: dónde van, qué piden y qué se le puede hacer a un archivo.
use gpui::{Pixels, Point};

use super::*;
use crate::{
    api::{Resuelta, Tarea},
    derecho::Pedir,
    enlaces::Cosa,
    medida::{self, med},
    menu::Item,
    terminal::Toque,
    visor::{self, Fuente, Tipo, Visor, tipo},
};

pub(super) const ANCHO_DERECHO: f32 = 420.;
const MEDIO: f32 = 480.; // lo menos que tiene que quedarle a la conversación para que el panel vaya al lado

pub(super) struct BordeDerecho;

impl Ventana {
    /// Con lugar va al lado de la conversación. Sin lugar no se abre solo: se pide, y va encima.
    pub(super) fn cabe_derecho(&self, window: &Window) -> bool {
        let lista = if self.acomodo.oculto { 0. } else { self.acomodo.ancho };
        medida::ventana(window).width - lista - self.acomodo.ancho_derecho >= MEDIO
    }

    pub(super) fn con_derecho(&self, window: &Window) -> bool {
        let pedido = if self.cabe_derecho(window) {
            !self.acomodo.sin_derecho
        } else {
            self.encima
        };
        pedido && !self.solo && self.en_sesion()
    }

    pub fn alternar_derecho(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.en_sesion() {
            return; // el panel es de la conversación: en otra vista no hay nada que rodear
        }
        let si = !self.con_derecho(window);
        self.solo = false;
        if self.cabe_derecho(window) {
            self.acomodo.sin_derecho = !si;
            self.acomodo.guardar();
        }
        self.encima = si;
        if !si {
            self.volver_al_medio(window, cx);
        }
        cx.notify();
    }

    fn abrir_derecho(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.centro = Centro::Sesion;
        if !self.con_derecho(window) {
            self.alternar_derecho(window, cx);
        }
    }

    pub(super) fn nueva_tarea(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.abrir_derecho(window, cx);
        self.derecho.update(cx, |d, cx| d.ir(Pestana::Tareas, cx));
        window.focus(&self.derecho.read(cx).foco_tarea(cx), cx);
    }

    /// El teclado vuelve a la conversación.
    pub fn volver_al_medio(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let f = self.foco_principal(cx).unwrap_or(self.foco.clone());
        window.focus(&f, cx);
    }

    pub fn guardar_pestana(&mut self, cx: &mut Context<Self>) {
        self.acomodo.pestana = self.derecho.read(cx).pestana();
        self.acomodo.guardar();
    }

    pub fn guardar_borradores(&mut self, cx: &mut Context<Self>) {
        self.acomodo.borradores = self.derecho.read(cx).borradores(cx);
        self.juntar_mensajes(cx);
        self.acomodo.guardar();
    }

    /// Lo que quedó a medio escribir en cada chat abierto. Los de sesiones que ya no existen se olvidan.
    pub(super) fn juntar_mensajes(&mut self, cx: &App) {
        let guardados = &mut self.acomodo.mensajes;
        for (id, c) in &self.chats {
            match c.read(cx).texto(cx) {
                t if t.trim().is_empty() => drop(guardados.remove(id)),
                t => drop(guardados.insert(id.clone(), t)),
            }
        }
        // Sin sesiones es que todavía no llegó la lista.
        if !self.estado.sessions.is_empty() {
            guardados.retain(|id, _| self.estado.sessions.iter().any(|s| s.id == *id));
        }
    }

    /// Antes de cerrar la ventana. Si las notas no se pudieron guardar, la primera vez avisa en lugar de cerrar.
    pub(super) fn al_cerrar(&mut self, cx: &mut Context<Self>) -> bool {
        self.guardar_borradores(cx);
        let bien = self.derecho.update(cx, |d, cx| d.guardar_ya(cx)) || self.cierra_igual;
        if !bien {
            self.cierra_igual = true;
            self.avisar(
                tr!("No se pudieron guardar las notas. Copialas antes de cerrar de nuevo.").into(),
                cx,
            );
        }
        bien
    }

    /// Lo que hay que mostrar en el panel cambió: otra sesión, otro estado.
    pub(super) fn poner_derecho(&mut self, cx: &mut Context<Self>) {
        let s = self.sesion();
        let cuenta = s.map(|s| match self.cuentas.get(&s.profile) {
            Some(c) if !c.label.is_empty() => c.label.clone(),
            _ => s.profile.clone(),
        });
        let (d, e) = (self.derecho.clone(), &self.estado);
        d.update(cx, |d, cx| d.poner(s, cuenta.unwrap_or_default(), e, cx));
    }

    /// Hace lo que le pida una parte de la ventana.
    pub(super) fn atender<T: gpui::EventEmitter<Pedir>>(de: &Entity<T>, window: &Window, cx: &mut Context<Self>) {
        cx.subscribe_in(de, window, |v, _, Pedir(hacer), window, cx| hacer(v, window, cx))
            .detach();
    }

    // ---------------------------------------------------------------- visor

    /// Muestra un archivo, un diff o un commit: al frente, o en el panel para tenerlo al lado de la conversación.
    pub fn ver(&mut self, f: Fuente, al_frente: bool, window: &mut Window, cx: &mut Context<Self>) {
        let serv = self.serv.clone();
        let x = cx.new(|cx| Visor::new(serv, f, al_frente, cx));
        cx.subscribe_in(&x, window, |v, x, e: &visor::Suceso, window, cx| match e {
            visor::Suceso::Cerrar => v.cerrar_frente(window, cx),
            visor::Suceso::AbrirEn(como, ruta) => v.abrir_en(como, ruta, cx),
            visor::Suceso::Toque(t) => v.toque_visor(x, t, window, cx),
        })
        .detach();
        if al_frente {
            olvidar_carteles(window, cx);
            let foco = x.read(cx).foco.clone();
            let antes = self.frente.take().map_or_else(|| window.focused(cx), |(_, f)| f);
            self.frente = Some((x, antes));
            window.focus(&foco, cx);
        } else {
            self.frente = None;
            self.abrir_derecho(window, cx);
            self.derecho.update(cx, |d, cx| d.poner_visor(x, cx));
            self.guardar_pestana(cx);
        }
        cx.notify();
    }

    pub(super) fn cerrar_frente(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((_, antes)) = self.frente.take() {
            let f = antes.or_else(|| self.foco_principal(cx)).unwrap_or(self.foco.clone());
            window.focus(&f, cx);
        }
        cx.notify();
    }

    pub fn toque_visor(&mut self, x: &Entity<Visor>, t: &Toque, window: &mut Window, cx: &mut Context<Self>) {
        let sesion = x.read(cx).fuente.sesion().to_string();
        let (cosa, pistas, donde, resto) = match t {
            Toque::Aviso(a) => return self.avisar(a.clone(), cx),
            Toque::Abrir { cosa: Cosa::Web(u), .. } => return self.abrir_en("browser", u, cx),
            Toque::Abrir { cosa, pistas, donde } => (Some(cosa), pistas, *donde, vec![]),
            Toque::Menu { cosa, pistas, donde } => {
                let (x1, x2) = (x.clone(), x.clone());
                let resto = vec![
                    Item::new(tr!("Copiar"), move |_, _, cx| x1.update(cx, |x, cx| x.copiar(cx)))
                        .icono("copiar")
                        .tecla("Ctrl+C")
                        .apagado(!x.read(cx).hay_seleccion()),
                    Item::new(tr!("Seleccionar todo"), move |_, _, cx| {
                        x2.update(cx, |x, cx| x.seleccionar_todo(cx))
                    })
                    .icono("seleccion"),
                ];
                (cosa.as_ref(), pistas, *donde, resto)
            }
        };
        match cosa {
            Some(c) => self.menu_cosa(&sesion, c.clone(), pistas.clone(), resto, donde, window, cx),
            None => self.abrir_menu(tr!("Texto").into(), resto, donde, window, cx),
        }
    }

    /// Lo que se le puede hacer a un archivo o a una carpeta, lo haya nombrado claude o esté en el panel.
    pub fn items_archivo(&self, sesion: &str, r: &Resuelta, linea: u32) -> Vec<Item> {
        let [r1, r2, r3, r4]: [String; 4] = std::array::from_fn(|_| r.path.clone());
        let falta = !r.exists;
        let f = Fuente::Archivo {
            sesion: sesion.into(),
            ruta: r.path.clone(),
            linea,
        };
        let f1 = f.clone();
        let sin_vista = falta || r.dir || tipo(&r.path) == Tipo::Afuera;
        let codigo = Item::new(tr!("Abrir en VS Code"), move |v, _, cx| v.abrir_linea("vscode", &r1, linea, cx));
        vec![
            Item::new(tr!("Ver el archivo"), move |v, window, cx| v.ver(f.clone(), true, window, cx))
                .icono("ojo")
                .apagado(sin_vista)
                .tecla(if falta { tr!("no existe") } else { "" }),
            Item::new(tr!("Ver el archivo en el panel derecho"), move |v, window, cx| {
                v.ver(f1.clone(), false, window, cx)
            })
            .icono("lateral")
            .apagado(sin_vista),
            codigo.icono("vscode").apagado(falta),
            Item::new(tr!("Abrir con su programa"), move |v, _, cx| v.abrir_en("default", &r2, cx))
                .icono("afuera")
                .apagado(falta || r.dir || remoto::otra().is_some()),
            Item::new(tr!("Mostrar en la carpeta"), move |v, _, cx| v.abrir_en("folder", &r3, cx))
                .icono("carpeta")
                .apagado(falta || remoto::otra().is_some()),
            Item::new(tr!("Copiar la ruta"), move |v, _, cx| v.copiar(&r4, cx)).icono("copiar"),
        ]
    }

    /// El menú de un archivo del panel. `rel` es su ruta desde la carpeta de la sesión: así lo entiende claude.
    pub fn menu_archivo(
        &mut self,
        sesion: &str,
        r: &Resuelta,
        rel: Option<&str>,
        donde: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(s) = self.una(sesion) else { return };
        let mut items = self.items_archivo(sesion, r, 0);
        let titulo = rel.unwrap_or(&r.path).to_string();
        if r.dir {
            let (ruta, ws, cuenta) = (r.path.clone(), s.workspace.clone(), s.profile.clone());
            items.push(
                Item::new(tr!("Nueva sesión en esta carpeta"), move |v, window, cx| {
                    v.abrir_nueva(Some(ws.clone()), window, cx);
                    v.en_nueva(cx, |n, cx| {
                        n.con_cuenta(&cuenta, cx);
                        n.en(&ruta, cx);
                    });
                })
                .icono("mas")
                .raya(),
            );
        }
        if s.kind == "claude" {
            let (id, texto) = (s.id.clone(), format!("@{titulo} "));
            let i = Item::new(tr!("Mencionar en la conversación"), move |v, window, cx| {
                v.escribir_en(&id, &texto, window, cx)
            });
            items.push(if r.dir { i } else { i.raya() }.icono("charla"));
        }
        self.abrir_menu(titulo, items, donde, window, cx);
    }

    /// Escribe en la conversación sin mandarlo: lo manda la persona.
    pub fn escribir_en(&mut self, id: &str, texto: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.elegida.as_deref() != Some(id) || !self.en_sesion() {
            self.elegir(id.into(), window, cx);
        }
        if let Some(c) = self.chats.get(id) {
            c.update(cx, |c, cx| c.escribir(texto, cx));
        } else if let Some(t) = self.abiertas.get(id) {
            t.update(cx, |t, cx| t.teclear(texto, cx));
        }
        self.volver_al_medio(window, cx);
    }

    // ---------------------------------------------------------------- tareas

    pub fn editar_tarea(&mut self, x: &Tarea, window: &mut Window, cx: &mut Context<Self>) {
        let ruta = format!("/api/tasks/{}", x.id);
        let guardar = move |v: &mut Self, n: String, _: &mut Window, cx: &mut Context<Self>| v.pedir("PATCH", ruta, json!({"text": n}), cx);
        self.pedir_nombre(tr!("Editar la tarea"), &x.text, guardar, window, cx);
    }

    /// No pregunta: se puede deshacer, y preguntar por cada una molesta más de lo que cuida.
    pub fn borrar_tarea(&mut self, x: Tarea, cx: &mut Context<Self>) {
        let ruta = format!("/api/tasks/{}", x.id);
        let despues = move |v: &mut Self, _: Value, cx: &mut Context<Self>| {
            let deshacer = move |v: &mut Self, _: &mut Window, cx: &mut Context<Self>| {
                let (s, x) = (v.serv.clone(), x.clone());
                let t = cx.background_executor().spawn(async move {
                    let n: Tarea = s.pedir("POST", "/api/tasks", json!({"workspace": x.workspace, "text": x.text}))?;
                    if x.done {
                        s.enviar("PATCH", &format!("/api/tasks/{}", n.id), json!({"done": true}))?;
                    }
                    anyhow::Ok(())
                });
                cx.spawn(async move |this, cx| {
                    if let Err(e) = t.await {
                        this.update(cx, |v, cx| {
                            v.avisar(trf!("No se pudo recuperar: {e:#}", "Couldn't restore it: {e:#}"), cx)
                        })
                        .ok();
                    }
                })
                .detach();
            };
            v.mostrar_aviso(
                tr!("Tarea borrada").into(),
                false,
                Some((tr!("Deshacer"), std::rc::Rc::new(deshacer))),
                cx,
            );
        };
        self.borrar(ruta, despues, cx);
    }

    // ---------------------------------------------------------------- dibujo

    pub(super) fn dibujar_derecho(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let encima = !self.cabe_derecho(window);
        let t = cx.global::<Tema>();
        let acento = t.acento;
        let borde = div()
            .id("borde-derecho")
            .absolute()
            .left(med(-3.))
            .top_0()
            .h_full()
            .w(med(6.))
            .cursor_col_resize()
            .hover(move |d| d.bg(acento.opacity(0.5)))
            .on_drag(BordeDerecho, |_, _, _, cx| cx.new(|_| Empty))
            .on_click(cx.listener(|v, e: &gpui::ClickEvent, _, cx| {
                if e.click_count() == 2 {
                    v.acomodo.ancho_derecho = ANCHO_DERECHO;
                    v.acomodo.guardar();
                    cx.notify();
                }
            }));
        let tope = medida::ventana(window).width - 48.;
        div()
            .flex_none()
            .h_full()
            .w(med(self.acomodo.ancho_derecho.min(tope)))
            .bg(t.barra)
            .border_l_1()
            .border_color(t.linea)
            .map(|d| {
                if encima {
                    d.occlude().absolute().right_0().top_0().shadow_lg()
                } else {
                    d.relative()
                }
            })
            .child(self.derecho.clone())
            .child(borde)
            .into_any_element()
    }

    pub(super) fn dibujar_frente(&self, cx: &mut Context<Self>) -> Option<Div> {
        let (x, _) = self.frente.as_ref()?;
        let t = cx.global::<Tema>();
        let cerrar = |v: &mut Self, _: &gpui::MouseDownEvent, window: &mut Window, cx: &mut Context<Self>| v.cerrar_frente(window, cx);
        let hoja = div()
            .w_full()
            .h_full()
            .max_w(med(1180.))
            .overflow_hidden()
            .rounded_xl()
            .bg(t.panel)
            .border_1()
            .border_color(t.linea)
            .shadow_lg()
            // Un clic adentro no es un clic en el fondo.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .child(x.clone());
        Some(
            div()
                .occlude()
                .absolute()
                .inset_0()
                .flex()
                .justify_center()
                .p(med(32.))
                .bg(gpui::black().opacity(0.25))
                .on_mouse_down(MouseButton::Left, cx.listener(cerrar))
                .child(hoja),
        )
    }
}
