//! La ventana: el árbol de workspaces a la izquierda; a la derecha las pestañas, la sesión elegida y su terminal de abajo.
mod acciones;
mod acomodo;
mod afuera;
mod ajustes;
mod apariencia;
mod arbol;
mod aspecto;
mod cabecera;
mod carteles;
mod consumo;
mod conversa;
mod dictado;
mod grilla;
mod jira;
mod lateral;
mod novedades;
mod primera;
mod prs;
mod remotas;
mod saltar;
mod version;

use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

use futures::{StreamExt, channel::mpsc};
use gpui::{
    AnyElement, AnyView, App, AppContext, Context, Div, DragMoveEvent, Empty, Entity, FocusHandle, Focusable, FontWeight, Hsla,
    InteractiveElement, IntoElement, KeyDownEvent, MouseButton, ParentElement, Render, ScrollHandle, SharedString, Stateful,
    StatefulInteractiveElement, Styled, Task, Window, div, prelude::FluentBuilder, px,
};
use serde::Deserialize;
use serde_json::{Value, json};

use self::{
    acomodo::Acomodo,
    aspecto::{fila, forma, marca, nombre, por_repo, tinta_estado},
    carteles::{Aviso, Cartel, Tapada},
};
pub use self::{
    acomodo::archivo_propio,
    aspecto::{acercar, corta, icono, legible, texto_estado},
    carteles::{cartel, olvidar_carteles},
};
use crate::{
    api::{Ajustes, Cuenta, Estado, Permiso, Recursos, Servidor, Sesion, Uso},
    chat::{self, Chat, Lectura},
    conexion::{Entrada, enlace},
    derecho::{Derecho, Pestana},
    dialogo::Dialogo,
    jira as tarjetas,
    medida::{self, med},
    menu::{Accion, Menu},
    modal::{AlFallar, Formulario, Listo, Trabajo},
    nueva::{Costumbre, Nueva, Pedido, conocidas},
    prs as github,
    remoto::{self, Pc},
    tema::{Tema, color},
    terminal::{Fin, Terminal},
    visor::Visor,
};
use acciones::COLORES;
use lateral::BordeDerecho;
use prs::Centro;
use remotas::Remota;

const ANCHO: f32 = 280.;
const ALTO: f32 = 260.;

/// Marcas de lo que se está arrastrando.
struct Borde;
struct BordeAbajo;
struct Llevada(String); // una sesión, hacia otro workspace o al lado de la que se mira

/// Lo que se despliega desde un botón de arriba.
#[derive(Clone, Copy, PartialEq)]
enum Panel {
    Recursos,
    Consumo,
    Apariencia,
}

pub type AlAceptar = Box<dyn FnOnce(&mut Ventana, String, bool, &mut Window, &mut Context<Ventana>)>;

pub struct Ventana {
    serv: Servidor,
    estado: Estado,
    cuentas: HashMap<String, Cuenta>,
    elegida: Option<String>,
    anterior: Option<String>, // la que se miraba antes que la elegida
    centro: Centro,
    pantalla: ajustes::Pantalla,
    bandeja: Entity<github::Bandeja>,
    jira: Entity<tarjetas::panel::Panel>,
    abiertas: HashMap<String, Entity<Terminal>>,
    chats: HashMap<String, Entity<Chat>>, // las que están en modo chat, en lugar de su terminal
    permisos: Vec<Permiso>,
    plegados: HashSet<String>, // repos plegados, "workspace:raíz"
    aviso: Option<Aviso>,
    novedades: Vec<novedades::Novedad>,
    enfocada: bool,
    avisos: usize, // cuántos hubo: el que vence no tiene que llevarse al siguiente
    acomodo: Acomodo,
    nueva: Option<Entity<Nueva>>,
    menu: Option<Entity<Menu>>,
    dialogo: Option<(Entity<Dialogo>, AlAceptar)>,
    modal: Option<(AnyView, FocusHandle)>, // un formulario: no se cierra con un clic afuera, se perdería lo escrito
    panel: Option<Panel>,
    ajustes: Ajustes,
    ajustes_guardados: Ajustes, // los que tiene el servidor
    guarda_tema: Option<Task<()>>,
    mas_temas: bool,
    volver: Option<FocusHandle>,              // quién tenía el foco antes de abrir algo encima
    abajo: HashMap<String, Entity<Terminal>>, // la terminal de abajo de cada sesión; sigue viva aunque no se vea
    abajo_vista: HashSet<String>,
    derecho: Entity<Derecho>,
    encima: bool,                                         // el panel de la derecha, abierto sin que entre al lado
    frente: Option<(Entity<Visor>, Option<FocusHandle>)>, // con quién tenía el foco
    cierra_igual: bool,
    version_nueva: Option<PathBuf>, // en el disco hay otra: con qué se reabre
    publicada: Option<String>,      // en internet hay una más nueva que esta
    sin_claude: bool,               // no está instalado, o el servidor no lo encuentra
    dictado: Option<dictado::Dictado>,
    conversa: Option<conversa::Conversa>,
    vueltas: usize,      // cuántas conversaciones se empezaron
    solo: bool,          // modo foco: sin lista ni pestañas
    rollo: ScrollHandle, // de las pestañas
    uso: HashMap<String, Uso>,
    recursos: Option<Recursos>,
    pcs: Vec<Pc>,
    remotas: HashMap<String, Remota>, // las ventanas de otras PCs que abrió esta
    cortada: bool,                    // esta es la ventana de otra PC y se cortó el túnel
    foco: FocusHandle,                // para que los atajos anden sin ninguna terminal abierta
    inicio: Option<Instant>,          // para medir el arranque con CM_MEDIR=1
    _tareas: Vec<Task<()>>,
}

impl Ventana {
    #[expect(clippy::too_many_lines, reason = "casi todo es la lista de campos")]
    pub fn new(
        serv: Servidor,
        ajustes: Ajustes,
        estado: Estado,
        cuentas: Vec<Cuenta>,
        inicio: Instant,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (tx, pulsos) = mpsc::unbounded();
        let (foco, rx) = mpsc::unbounded::<String>();
        let red = cx.background_executor().spawn(enlace(serv.clone(), "/ws/events".into(), tx, rx));
        let lee = Self::seguir(serv.clone(), pulsos, window, cx);
        cx.set_global(Tapada {
            si: false,
            vez: 0,
            quieto: None,
        });
        let mide = consumo::medir(serv.clone(), window, cx);
        let version = version::vigilar(window, cx);
        let publicada = version::preguntar(serv.clone(), cx);
        // Con la ventana enfocada el servidor no manda avisos al escritorio, y el tamaño de la terminal lo pone esta ventana.
        let avisar = move |v: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
            let activa = window.is_window_active();
            v.enfocada = activa;
            foco.unbounded_send(json!({"t": "focus", "on": activa}).to_string()).ok();
            if activa && v.en_sesion() {
                v.reclamar(cx);
            }
            if activa {
                v.leer_pcs(cx); // la lista también se cambia desde la otra ventana
                if v.sin_claude {
                    v.buscar_claude(cx); // puede volver de instalarlo
                }
            }
            cx.notify();
        };
        cx.observe_window_activation(window, avisar).detach();
        let acomodo = Acomodo::leer();
        cx.set_global(Lectura::new(acomodo.letra_chat, acomodo.ancho_chat));
        let derecho = {
            let (s, p, b) = (serv.clone(), acomodo.pestana, acomodo.borradores.clone());
            cx.new(|cx| Derecho::new(s, p, b, window, cx))
        };
        Self::atender(&derecho, window, cx);
        let bandeja = {
            let (s, c) = (serv.clone(), acomodo.bandeja.clone());
            cx.new(|cx| github::Bandeja::new(s, c, cx))
        };
        Self::atender(&bandeja, window, cx);
        cx.observe(&bandeja, |_, _, cx| cx.notify()).detach();
        let jira = {
            let (s, c) = (serv.clone(), acomodo.jira.clone());
            cx.new(|cx| tarjetas::panel::Panel::new(s, c, cx))
        };
        Self::atender(&jira, window, cx);
        cx.observe(&jira, |_, _, cx| cx.notify()).detach();
        let este = cx.weak_entity();
        window.on_window_should_close(cx, move |_, cx| este.update(cx, |v, cx| v.al_cerrar(cx)).unwrap_or(true));
        let mut v = Self {
            serv,
            estado: Estado::default(),
            cuentas: cuentas.into_iter().map(|c| (c.name.clone(), c)).collect(),
            elegida: None,
            anterior: None,
            centro: Centro::default(),
            pantalla: ajustes::Pantalla::new(cx),
            bandeja,
            jira,
            abiertas: HashMap::new(),
            chats: HashMap::new(),
            permisos: vec![],
            plegados: HashSet::new(),
            aviso: None,
            novedades: vec![],
            enfocada: false,
            avisos: 0,
            acomodo,
            nueva: None,
            menu: None,
            dialogo: None,
            modal: None,
            panel: None,
            ajustes_guardados: ajustes.clone(),
            ajustes,
            guarda_tema: None,
            mas_temas: false,
            volver: None,
            abajo: HashMap::new(),
            abajo_vista: HashSet::new(),
            derecho,
            encima: false,
            frente: None,
            cierra_igual: false,
            version_nueva: None,
            publicada: None,
            sin_claude: false,
            dictado: None,
            conversa: None,
            vueltas: 0,
            solo: false,
            rollo: ScrollHandle::new(),
            uso: HashMap::new(),
            recursos: None,
            pcs: vec![],
            remotas: HashMap::new(),
            cortada: false,
            foco: cx.focus_handle(),
            inicio: std::env::var_os("CM_MEDIR").map(|_| inicio),
            _tareas: vec![red, lee, mide, version, publicada],
        };
        v.actualizar(estado, cx);
        v.leer_pcs(cx);
        v.buscar_claude(cx);
        window.focus(&v.foco, cx);
        // Si se cierra lo que tenía el foco (la sesión que se miraba), sin esto no llegan más teclas ni andan los atajos.
        cx.on_focus_lost(window, |v, window, cx| {
            let foco = v.foco_de_arriba(cx).or_else(|| v.foco_principal(cx)).unwrap_or(v.foco.clone());
            window.focus(&foco, cx);
        })
        .detach();
        v
    }

    /// Vuelve a leer el estado cada vez que el servidor avisa que algo cambió.
    fn seguir(s: Servidor, mut pulsos: mpsc::UnboundedReceiver<Entrada>, window: &mut Window, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn_in(window, async move |this, cx| {
            while pulsos.next().await.is_some() {
                while pulsos.try_recv().is_ok() {}
                let s = s.clone();
                let pedido = async move {
                    (
                        s.leer::<Estado>(crate::api::ESTADO),
                        s.leer("/api/usage"),
                        s.leer("/api/permissions"),
                    )
                };
                let (e, uso, permisos) = cx.background_executor().spawn(pedido).await;
                let vivo = this.update_in(cx, |v: &mut Self, window, cx| {
                    if let Ok(p) = permisos {
                        v.permisos = p;
                    }
                    if let Ok(u) = uso {
                        v.poner_uso(u, cx);
                    }
                    v.jira.update(cx, |j, cx| j.pulso(cx));
                    if let Ok(e) = e {
                        v.actualizar(e, cx);
                        v.abrir_vista(window, cx);
                    }
                });
                if vivo.is_err() {
                    return;
                }
                // Como mucho un pedido cada 400 ms, igual que la ventana actual: claude trabajando manda pulsos sin parar.
                cx.background_executor().timer(Duration::from_millis(400)).await;
            }
        })
    }

    fn actualizar(&mut self, mut e: Estado, cx: &mut Context<Self>) {
        e.workspaces.sort_by_key(|w| w.order);
        e.sessions.sort_by_key(|s| s.order);
        // Una sesión borrada (desde acá, el celular u otra ventana) cierra su terminal.
        self.abiertas.retain(|id, _| e.sessions.iter().any(|s| s.id == *id));
        self.abajo.retain(|id, _| e.sessions.iter().any(|s| s.id == *id));
        if self.elegida.as_ref().is_some_and(|id| !e.sessions.iter().any(|s| s.id == *id)) {
            self.elegida = None;
        }
        self.depurar_grilla(&e);
        // Cambió de modo, desde acá o desde otro lado: lo que estaba abierto ya no es lo que hay que mostrar.
        let en_chat = |id: &String| e.sessions.iter().any(|s| s.id == *id && s.en_chat());
        self.abiertas.retain(|id, _| !en_chat(id));
        self.juntar_mensajes(cx); // antes de cerrar los que pasaron a verse como terminal
        self.chats.retain(|id, _| en_chat(id));
        for (id, c) in &self.chats {
            if let Some(s) = e.sessions.iter().find(|s| s.id == *id) {
                c.update(cx, |c, cx| {
                    c.refrescar(s, cx);
                    c.poner_pedidos(&self.permisos, cx);
                });
            }
        }
        let antes = std::mem::replace(&mut self.estado, e).sessions;
        self.mirar_novedades(&antes, cx);
        self.poner_vinculadas(cx);
        self.poner_derecho(cx);
        cx.notify();
    }

    fn chat(&self) -> Option<&Entity<Chat>> {
        self.chats.get(self.elegida.as_ref()?)
    }

    /// Quién recibe lo que se escribe: el chat o la terminal de la sesión que se mira.
    fn foco_principal(&self, cx: &App) -> Option<FocusHandle> {
        match self.centro {
            Centro::Sesion => {}
            Centro::Prs => return Some(self.bandeja.read(cx).foco(cx)),
            Centro::Jira => return Some(self.jira.read(cx).foco(cx)),
            Centro::Ajustes => return Some(self.pantalla.foco.clone()),
        }
        let terminal = || self.actual().map(|t| t.focus_handle(cx));
        self.chat().map(|c| c.read(cx).foco(cx)).or_else(terminal)
    }

    /// Que las sesiones a la vista tengan abierto lo suyo. Al terminar tiene el foco la elegida, solo si no lo tenía otra cosa.
    fn abrir_vista(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for s in self.a_la_vista() {
            self.abrir_una(s, window, cx);
        }
    }

    fn abrir_una(&mut self, s: Sesion, window: &mut Window, cx: &mut Context<Self>) {
        if self.chats.contains_key(&s.id) || self.abiertas.contains_key(&s.id) {
            return;
        }
        if s.en_chat() {
            let c = cx.new(|cx| Chat::new(self.serv.clone(), s.clone(), cx));
            c.update(cx, |c, cx| {
                c.poner_pedidos(&self.permisos, cx);
                if let Some(t) = self.acomodo.mensajes.get(&s.id) {
                    c.escribir(t, cx);
                }
            });
            self.atender_chat(&c, &s.id, window, cx);
            self.chats.insert(s.id, c);
        } else {
            let t = cx.new(|cx| Terminal::remota(self.serv.clone(), &s, cx));
            self.atender_toques(&t, &s.id, window, cx);
            self.abiertas.insert(s.id, t);
        }
        if window.focused(cx).is_none_or(|f| f == self.foco)
            && let Some(f) = self.foco_principal(cx)
        {
            window.focus(&f, cx);
        }
        cx.notify();
    }

    fn actual(&self) -> Option<&Entity<Terminal>> {
        self.abiertas.get(self.elegida.as_ref()?)
    }

    fn sesion(&self) -> Option<&Sesion> {
        let id = self.elegida.as_ref()?;
        self.estado.sessions.iter().find(|s| s.id == *id)
    }

    pub fn elegir(&mut self, id: String, window: &mut Window, cx: &mut Context<Self>) {
        if !self.estado.sessions.iter().any(|s| s.id == id) {
            return;
        }
        self.traer_a_la_grilla(&id);
        if self.elegida.as_ref() != Some(&id) {
            self.anterior = self.elegida.take();
        }
        self.elegida = Some(id.clone());
        self.centro = Centro::Sesion;
        self.depurar_novedades();
        self.poner_derecho(cx);
        self.abrir_vista(window, cx);
        if let Some(f) = self.foco_principal(cx) {
            window.focus(&f, cx);
        }
        self.pedir("POST", format!("/api/sessions/{id}/seen"), json!({}), cx);
        if let Some(i) = self.pestanas().iter().position(|s| s.id == id) {
            self.rollo.scroll_to_item(i);
        }
        cx.notify();
    }

    /// Abre el buscador de sesión nueva. Con `workspace` (el + de un workspace) la sesión va ahí sí o sí.
    pub fn abrir_nueva(&mut self, workspace: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        self.tapar(window, cx);
        // La carpeta de la sesión actual va primero, y después las de su workspace: es lo que más se repite.
        let ws = self.sesion().map(|s| s.workspace.clone());
        let mut sesiones: Vec<&Sesion> = self.estado.sessions.iter().collect();
        sesiones.sort_by_key(|s| (Some(&s.id) != self.elegida.as_ref(), Some(&s.workspace) != ws.as_ref()));
        let conocidas = conocidas(sesiones.into_iter());
        let mut cuentas: Vec<Cuenta> = self.cuentas.values().cloned().collect();
        cuentas.sort_by(|a, b| a.name.cmp(&b.name));
        let workspaces = self.estado.workspaces.clone();
        // Hasta que se cree una desde acá, vale lo que ya usan las sesiones abiertas.
        let ultima = self.estado.sessions.iter().rev().find(|s| s.kind == "claude");
        let costumbre = self.acomodo.costumbre.clone().unwrap_or_else(|| Costumbre {
            arranque: ultima.map(|s| s.runtime.clone()).unwrap_or_default(),
            completa: ultima.is_some_and(|s| s.fullscreen),
        });
        let serv = self.serv.clone();
        let n = cx.new(|cx| Nueva::new(serv, cuentas, workspaces, conocidas, workspace, costumbre, window, cx));
        cx.subscribe_in(&n, window, |v, _, p, window, cx| match p {
            Pedido::Cerrar => v.cerrar_nueva(window, cx),
            Pedido::Crear {
                ruta,
                sesion,
                jira,
                recordar,
            } => v.crear(ruta.clone(), sesion.clone(), jira.clone(), recordar.clone(), window, cx),
        })
        .detach();
        let foco = n.read(cx).buscador.read(cx).foco.clone();
        window.focus(&foco, cx);
        self.nueva = Some(n);
        cx.notify();
    }

    fn cerrar_nueva(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.nueva = None;
        self.destapar(window, cx);
    }

    fn crear(
        &mut self,
        a_donde: String,
        cuerpo: Value,
        jira: Option<Value>,
        recordar: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let recordar = recordar.zip(cuerpo["cwd"].as_str().map(String::from));
        let (s, panel) = (self.serv.clone(), self.nueva.clone());
        let costumbre = (cuerpo["kind"] == "claude").then(|| Costumbre {
            arranque: cuerpo["runtime"].as_str().unwrap_or_default().into(),
            completa: cuerpo["fullscreen"] == true,
        });
        let t = cx.background_executor().spawn(async move {
            let nueva: Sesion = s.pedir("POST", &a_donde, cuerpo)?;
            // La sesión ya existe: si la tarjeta no se puede vincular se avisa, pero no se da por fallida.
            let ruta = format!("/api/sessions/{}/jira", nueva.id);
            let falla = jira.and_then(|j| s.enviar("PUT", &ruta, j).err());
            Ok::<_, anyhow::Error>((nueva.id, s.leer::<Estado>(crate::api::ESTADO)?, falla))
        });
        cx.spawn_in(window, async move |this, cx| {
            let r = t.await;
            this.update_in(cx, |v, window, cx| match r {
                Ok((id, e, falla)) => {
                    v.actualizar(e, cx);
                    if let Some(c) = costumbre {
                        v.acomodo.costumbre = Some(c);
                        v.acomodo.guardar();
                    }
                    if let Some((clave, carpeta)) = recordar {
                        v.acomodo.carpetas.insert(clave, carpeta);
                        v.acomodo.guardar();
                    }
                    if let Some(f) = falla {
                        v.avisar(
                            trf!(
                                "La sesión se creó, pero no se pudo vincular la tarjeta: {f:#}",
                                "The session was created, but the issue couldn't be linked: {f:#}"
                            ),
                            cx,
                        );
                    }
                    // Si mientras tanto se cerró el panel, la sesión queda en la lista pero no se roba el foco.
                    if panel.is_some() && v.nueva == panel {
                        v.nueva = None;
                        v.volver = None;
                        cx.global_mut::<Tapada>().si = false;
                        v.estrenar(id, window, cx);
                    }
                }
                Err(e) => match panel.filter(|p| v.nueva.as_ref() == Some(p)) {
                    Some(p) => p.update(cx, |n, cx| {
                        n.creando = false;
                        n.error = Some(trf!("No se pudo crear: {e:#}", "Couldn't create it: {e:#}").into());
                        cx.notify();
                    }),
                    None => v.avisar(trf!("No se pudo crear la sesión: {e:#}", "Couldn't create the session: {e:#}"), cx),
                },
            })
            .ok();
        })
        .detach();
    }

    fn alternar_panel(&mut self, cx: &mut Context<Self>) {
        self.acomodo.oculto = !self.acomodo.oculto;
        self.acomodo.guardar();
        cx.notify();
    }

    /// Las sesiones que se ven en el árbol, de arriba a abajo.
    fn visibles(&self) -> Vec<String> {
        let mut ids = vec![];
        for w in self.estado.workspaces.iter().filter(|w| !w.collapsed) {
            for (raiz, items) in por_repo(&self.del_workspace(&w.id)) {
                if items.len() == 1 || !self.plegados.contains(&format!("{}:{raiz}", w.id)) {
                    ids.extend(items.iter().map(|s| s.id.clone()));
                }
            }
        }
        ids
    }

    /// Los atajos de la ventana, los mismos que en la versión web. Se miran antes de que la tecla llegue a la terminal.
    fn atajo(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let m = &e.keystroke.modifiers;
        if e.keystroke.key == "," && m.control && !m.shift && !m.alt && self.foco_de_arriba(cx).is_none() {
            self.ver_ajustes(window, cx);
            return cx.stop_propagation();
        }
        if e.keystroke.key == "escape" && !m.modified() && (self.dictando() || self.conversando()) && self.foco_de_arriba(cx).is_none() {
            self.cancelar_dictado(cx);
            return cx.stop_propagation();
        }
        if !(m.control && m.shift) || m.alt || m.platform || self.foco_de_arriba(cx).is_some() {
            return;
        }
        match e.keystroke.key.to_lowercase().as_str() {
            "n" => self.abrir_nueva(None, window, cx),
            "p" => self.saltar(window, cx),
            "b" => self.alternar_panel(cx),
            "e" => self.alternar_derecho(window, cx),
            "k" => self.nueva_tarea(window, cx),
            "j" => self.alternar_abajo(window, cx),
            "a" => self.ir_a_la_que_espera(window, cx),
            "m" => self.alternar_dictado(window, cx),
            "g" => self.alternar_grilla(window, cx),
            "f" => {
                self.solo = !self.solo;
                cx.notify();
            }
            k @ ("up" | "down") => {
                let ids = if self.en_grilla() {
                    self.acomodo.celdas.clone()
                } else {
                    self.visibles()
                };
                if ids.is_empty() {
                    return;
                }
                let n = ids.len();
                let va = match (ids.iter().position(|i| Some(i) == self.elegida.as_ref()), k) {
                    (Some(i), "down") => (i + 1) % n,
                    (Some(i), _) => (i + n - 1) % n,
                    (None, _) => 0,
                };
                self.elegir(ids[va].clone(), window, cx);
            }
            _ => return,
        }
        cx.stop_propagation();
    }

    /// Manda un pedido sin frenar la ventana; si falla, el motivo queda a la vista.
    pub fn pedir(&mut self, metodo: &'static str, ruta: String, cuerpo: Value, cx: &mut Context<Self>) {
        self.pedir_o(metodo, ruta, cuerpo, |_| {}, cx);
    }

    /// Como `pedir`, con algo más para hacer si falla.
    pub fn pedir_o(
        &mut self,
        metodo: &'static str,
        ruta: String,
        cuerpo: Value,
        si_falla: impl FnOnce(&mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        let s = self.serv.clone();
        let t = cx.background_executor().spawn(async move { s.enviar(metodo, &ruta, cuerpo) });
        cx.spawn(async move |this, cx| {
            if let Err(e) = t.await {
                this.update(cx, |v, cx| {
                    si_falla(cx);
                    v.avisar(trf!("No se pudo: {e:#}", "That didn't work: {e:#}"), cx);
                })
                .ok();
            }
        })
        .detach();
    }

    /// Le pide algo al servidor y sigue con lo que contestó. Si falla, el motivo queda a la vista.
    fn hacer(
        &mut self,
        que: impl FnOnce(&Servidor) -> anyhow::Result<Value> + Send + 'static,
        listo: impl FnOnce(&mut Self, Value, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        let s = self.serv.clone();
        let t = cx.background_executor().spawn(async move { que(&s) });
        cx.spawn(async move |this, cx| {
            let r = t.await;
            this.update(cx, |v, cx| match r {
                Ok(r) => listo(v, r, cx),
                Err(e) => v.avisar(trf!("No se pudo: {e:#}", "That didn't work: {e:#}"), cx),
            })
            .ok();
        })
        .detach();
    }

    fn abrir_terminal(&mut self, carpeta: String, cx: &mut Context<Self>) {
        // xdg-terminal-exec abre la terminal que la persona tenga elegida; la carpeta va por el directorio del proceso.
        let r = match remoto::otra() {
            None => remotas::correr_aca("xdg-terminal-exec", &[], Some(&carpeta)),
            Some(o) => {
                let args: Vec<String> = std::iter::once("ssh".into()).chain(o.terminal(&carpeta)).collect();
                remotas::correr_aca("xdg-terminal-exec", &args, None)
            }
        };
        if let Err(e) = r {
            self.avisar(trf!("No pude abrir la terminal: {e}", "Couldn't open the terminal: {e}"), cx);
        }
    }
}

/// Tapa lo de atrás; un clic afuera cierra lo que esté abierto.
fn velo(cx: &Context<Ventana>) -> Div {
    let cerrar = |v: &mut Ventana, _: &gpui::MouseDownEvent, window: &mut Window, cx: &mut Context<Ventana>| v.destapar(window, cx);
    div()
        .occlude()
        .absolute()
        .inset_0()
        .on_mouse_down(MouseButton::Left, cx.listener(cerrar))
        .on_mouse_down(MouseButton::Right, cx.listener(cerrar))
}

/// Tapa lo de atrás sin cerrarse con un clic.
fn velo_quieto() -> Div {
    div().occlude().absolute().inset_0()
}

/// Lo más alta que puede ser la terminal de abajo sin dejar a la de arriba sin lugar.
fn tope_abajo(window: &Window) -> f32 {
    (medida::ventana(window).height - 260.).max(90.)
}

impl Render for Ventana {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        medida::poner_zoom(cx.global::<Tema>().zoom, window);
        self.enfocada = window.is_window_active(); // al abrir ya puede estarlo, sin que haya cambiado nada
        if let Some(i) = self.inicio {
            let lista = self.elegida.is_none() || self.chat().is_some() || self.actual().is_some_and(|t| t.read(cx).lista());
            if lista {
                self.inicio = None;
                window.on_next_frame(move |_, _| eprintln!("primer cuadro: {} ms", i.elapsed().as_millis()));
            }
        }
        let derecha = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .when(!self.solo, |d| d.child(self.tira(window, cx)));
        let vista = self.chat().map(|c| AnyView::from(c.clone()));
        let vista = vista.or_else(|| self.actual().map(|t| AnyView::from(t.clone())));
        let centro = self.dibujar_centro(window, cx);
        let encima = cx.global::<Tema>().encima;
        let derecha = match (self.sesion().cloned(), vista) {
            _ if centro.is_some() => derecha.child(div().flex_1().min_h_0().children(centro)),
            (Some(s), Some(vista)) => derecha
                .child(self.cabecera(&s, window, cx))
                .child(
                    div()
                        .id("medio")
                        .flex_1()
                        .min_h_0()
                        .drag_over::<Llevada>(move |d, _, _, _| d.bg(encima))
                        .on_drop(cx.listener(|v, l: &Llevada, window, cx| v.al_lado(&l.0, window, cx)))
                        .child(if self.en_grilla() {
                            self.dibujar_grilla(window, cx)
                        } else {
                            vista.into_any_element()
                        }),
                )
                .children(self.panel_abajo(&s, window, cx)),
            _ => derecha.child(self.sin_sesion(cx)),
        };
        let arbol = (!self.acomodo.oculto && !self.solo).then(|| self.arbol(cx).into_any_element());
        let lateral = self.con_derecho(window);
        self.derecho.update(cx, |d, cx| d.mostrar(lateral, cx));
        let le_saca = if self.cabe_derecho(window) {
            self.acomodo.ancho_derecho
        } else {
            0.
        };
        let lateral = lateral.then(|| (self.dibujar_derecho(window, cx).into_any_element(), le_saca));
        let panel = self.panel.map(|p| self.desplegado(p, cx));
        let novedades = self.dibujar_novedades(window, cx);
        div()
            .id("ventana")
            .track_focus(&self.foco)
            .capture_key_down(cx.listener(Self::atajo))
            .on_key_down(cx.listener(|v, e: &KeyDownEvent, window, cx| {
                if e.keystroke.key == "escape" && v.panel.is_some() {
                    v.destapar(window, cx);
                } else if v.panel == Some(Panel::Apariencia) && v.tecla_apariencia(&e.keystroke.key, cx) {
                    cx.stop_propagation();
                }
            }))
            .on_drag_move(cx.listener(|v, e: &DragMoveEvent<Borde>, window, cx| {
                v.acomodo.ancho = medida::a_medida(e.event.position.x, window).clamp(220., 560.);
                cx.notify();
            }))
            .on_drag_move(cx.listener(|v, e: &DragMoveEvent<BordeAbajo>, window, cx| {
                let alto = window.viewport_size().height;
                v.acomodo.alto = medida::a_medida(alto - e.event.position.y, window).clamp(90., tope_abajo(window));
                cx.notify();
            }))
            .on_drag_move(cx.listener(|v, e: &DragMoveEvent<BordeDerecho>, window, cx| {
                let ventana = medida::ventana(window).width;
                let lista = if v.acomodo.oculto { 0. } else { v.acomodo.ancho };
                // Arrastrando no se pasa de «al lado» a «encima»: el panel saltaría bajo el mouse.
                let tope = if v.cabe_derecho(window) {
                    ventana - lista - 480.
                } else {
                    ventana - 48.
                };
                v.acomodo.ancho_derecho = (ventana - medida::a_medida(e.event.position.x, window)).clamp(340., tope.max(340.));
                cx.notify();
            }))
            .on_drop(cx.listener(|v, _: &BordeDerecho, _, _| v.acomodo.guardar()))
            .on_drop(cx.listener(|v, _: &Borde, _, _| v.acomodo.guardar()))
            .on_drop(cx.listener(|v, _: &BordeAbajo, _, _| v.acomodo.guardar()))
            .size_full()
            .child(self.adentro(arbol, derecha, lateral, panel, novedades, cx))
    }
}

impl Ventana {
    /// Va en un elemento aparte del que tiene el foco de la ventana: hacer clic en un botón no tiene que sacárselo a la terminal.
    fn adentro(
        &self,
        arbol: Option<AnyElement>,
        derecha: Div,
        lateral: Option<(AnyElement, f32)>, // y cuánto le saca a la conversación
        panel: Option<AnyElement>,
        novedades: Option<Div>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let (lateral, tapa) = lateral.unzip();
        let t = cx.global::<Tema>();
        div()
            .on_any_mouse_down(|_, window, _| window.prevent_default())
            .size_full()
            .relative()
            .flex()
            .bg(t.panel)
            .text_color(t.texto)
            .text_size(med(13.5))
            .font_family(t.fuente_ui.clone())
            .children(arbol)
            .child(derecha)
            .children(lateral)
            .children(novedades) // debajo de los diálogos: no pueden tapar lo que se está contestando
            .children(self.dibujar_frente(cx))
            .children(panel.map(|p| velo(cx).child(p)))
            .children(self.menu.clone().map(|m| velo(cx).child(m)))
            .children(self.dialogo.as_ref().map(|(d, _)| {
                let d = div()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(d.clone());
                velo(cx)
                    .flex()
                    .justify_center()
                    .items_start()
                    .pt(med(120.))
                    .bg(gpui::black().opacity(0.25))
                    .child(d)
            }))
            .children(self.modal.clone().map(|(m, _)| {
                velo_quieto()
                    .flex()
                    .justify_center()
                    .items_start()
                    .py(med(64.))
                    .bg(gpui::black().opacity(0.25))
                    .child(m)
            }))
            .children(self.nueva.clone().map(|n| {
                div()
                    .id("velo")
                    .occlude()
                    .absolute()
                    .inset_0()
                    .flex()
                    .justify_center()
                    .items_start()
                    .pt(med(48.))
                    .bg(gpui::black().opacity(0.25))
                    .on_mouse_down(MouseButton::Left, cx.listener(|v, _, window, cx| v.cerrar_nueva(window, cx)))
                    // Un clic adentro del panel no es un clic en el velo.
                    .child(div().on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()).child(n))
            }))
            .children(self.dibujar_dictado(tapa.unwrap_or(0.), cx))
            .children(self.dibujar_aviso(cx))
    }
}
