//! El modo chat: la misma conversación de la sesión, sin terminal. Acá están el estado y las acciones; el dibujo está repartido en
//! `hilo` (los mensajes), `caja` (donde se escribe), `permiso` (lo que claude pregunta) y `capas` (lo que se despliega).
mod caja;
mod capas;
mod dibujo;
mod herramienta;
mod hilo;
mod linea;
mod permiso;
mod reductor;
mod rollo;

use std::{
    collections::{HashMap, HashSet},
    rc::Rc,
    sync::Arc,
    time::Duration,
};

use futures::{StreamExt, channel::mpsc};
use gpui::{
    AppContext, Context, Entity, EventEmitter, ExternalPaths, FocusHandle, FollowMode, Global, Image, InteractiveElement, IntoElement,
    KeyDownEvent, ListAlignment, ListState, ParentElement, Pixels, Render, SharedString, Styled, Task, Window, div, px,
};
use serde_json::{Value, json};

use self::{
    caja::{Adjunto, Barra},
    capas::{Capa, Contexto},
    hilo::{Contenido, Fila},
    linea::{Cierre, Paso, historial, seguir},
    reductor::Estado,
};
use crate::{
    api::{Permiso, Servidor, Sesion},
    deslizador::Deslizador,
    escrito::{Cual, Seleccion, editor::Editor},
    modelos::Catalogo,
    tema::Tema,
    terminal::Toque,
    voz::Voz,
};

/// Cómo se lee el chat. Vale para todos los chats de la ventana.
#[derive(Clone, Copy, PartialEq)]
pub struct Lectura {
    pub letra: f32,
    pub ancho: f32, // de la columna
}
impl Global for Lectura {}

impl Lectura {
    pub const LETRA: f32 = 14.;
    pub const ANCHOS: [(&'static str, f32); 3] = [("Cómodo", 820.), ("Amplio", 1100.), ("Completo", 100_000.)];

    /// Con lo guardado, que puede faltar o estar mal.
    pub fn new(letra: f32, ancho: f32) -> Self {
        let ancho = Self::ANCHOS.iter().map(|a| a.1).find(|a| *a == ancho).unwrap_or(Self::ANCHOS[0].1);
        let letra = if letra > 0. { letra.clamp(11., 22.) } else { Self::LETRA };
        Self { letra, ancho }
    }
}

/// Lo que el chat le pide a la ventana.
pub enum Suceso {
    Toque(Toque),
    Lectura(Lectura),
    Dictar(Dictar),
    /// Cambió lo que se está escribiendo y conviene guardarlo.
    Borrador,
}

/// Los pasos de dictar en la caja. El micrófono lo maneja la ventana.
#[derive(Clone, Copy, PartialEq)]
pub enum Dictar {
    /// Empieza, o termina y deja lo dictado escrito.
    Alternar,
    Mandar,
    Descartar,
    /// Entra al modo conversación.
    Conversar,
}

#[derive(Clone, Copy, PartialEq)]
enum Conexion {
    Cargando,
    Abierta,
    /// Hay historial pero claude no corre: mirar no cuesta un proceso. Arranca con el próximo mensaje.
    Inactiva,
    Reconectando,
}

pub struct Chat {
    serv: Servidor,
    sesion: Sesion,
    estado: Estado,
    conexion: Conexion,
    linea: Option<Task<()>>, // reemplazarla corta la anterior
    error: Option<SharedString>,
    nota: Option<SharedString>,
    corte: bool, // se apretó Parar: claude cierra ese turno como si fuera un error, y no lo es
    pedidos: Vec<Permiso>,
    respuestas: HashMap<(String, usize), Vec<String>>, // a las preguntas de claude, por pedido y pregunta
    contestando: HashSet<String>,
    // el hilo
    filas: Vec<Fila>,
    lista: ListState,
    agarre: Option<Pixels>,                // de dónde se tiene la barra de desplazamiento
    resumenes: HashMap<u64, SharedString>, // de los turnos plegados
    todos: bool,                           // también los turnos viejos
    abiertos: HashSet<u64>,                // turnos anteriores desplegados
    desplegadas: HashSet<(u64, u32)>,      // herramientas
    enteras: HashSet<(u64, u32)>,          // sin recortar lo largo
    leido: HashMap<Cual, (u64, Rc<Contenido>)>,
    marca: Seleccion,
    copiables: Vec<(&'static str, String)>, // lo del último clic derecho
    raya: Option<u64>,                      // la del mapa que tiene el mouse
    imagenes: HashMap<String, Option<Arc<Image>>>,
    grande: Option<Arc<Image>>, // la que se está mirando a pantalla completa
    late: bool,
    latido: Option<Task<()>>,
    // la caja
    editor: Entity<Editor>,
    guarda: Option<Task<()>>, // el borrador, un rato después de dejar de escribir
    adjuntos: Vec<Adjunto>,
    numero: usize,
    barra: Barra,
    voz: Option<Voz>, // se está dictando acá
    // lo que se despliega
    capa: Option<Capa>,
    marcada: usize,
    catalogo: Catalogo,
    esfuerzo: Entity<Deslizador>,
    aplica: Option<Task<()>>,
    letra: Entity<Deslizador>,
    contexto: Option<Contexto>,
    sin_contexto: Option<SharedString>, // por qué no se pudo calcular
    pide_contexto: bool,
}
impl EventEmitter<Suceso> for Chat {}

impl Chat {
    pub fn new(serv: Servidor, sesion: Sesion, cx: &mut Context<Self>) -> Self {
        let editor = cx.new(|cx| Editor::new(tr!("Escribile a Claude…"), cx));
        cx.subscribe(&editor, Self::del_editor).detach();
        let esfuerzo = cx.new(Deslizador::new);
        cx.observe(&esfuerzo, |c, _, cx| c.cambio_esfuerzo(cx)).detach();
        let letra = cx.new(Deslizador::new);
        capas::poner_letra(&letra, cx);
        cx.observe(&letra, |c, _, cx| c.cambio_letra(cx)).detach();
        cx.observe_global::<Lectura>(|c, cx| {
            capas::poner_letra(&c.letra, cx);
            c.lista.remeasure();
            cx.notify();
        })
        .detach();
        cx.observe_global::<Tema>(|c, _| c.lista.remeasure()).detach(); // con otro zoom cambian los altos
        let lista = ListState::new(0, ListAlignment::Top, px(400.));
        lista.set_follow_mode(FollowMode::Tail);
        let mut c = Self {
            serv,
            sesion,
            estado: Estado::default(),
            conexion: Conexion::Cargando,
            linea: None,
            error: None,
            nota: None,
            corte: false,
            pedidos: vec![],
            respuestas: HashMap::new(),
            contestando: HashSet::new(),
            filas: vec![],
            lista,
            agarre: None,
            resumenes: HashMap::new(),
            todos: false,
            abiertos: HashSet::new(),
            desplegadas: HashSet::new(),
            enteras: HashSet::new(),
            leido: HashMap::new(),
            marca: Seleccion::default(),
            copiables: vec![],
            raya: None,
            imagenes: HashMap::new(),
            grande: None,
            late: false,
            latido: None,
            editor,
            guarda: None,
            adjuntos: vec![],
            numero: 0,
            barra: Barra::default(),
            voz: None,
            capa: None,
            marcada: 0,
            catalogo: Catalogo::default(),
            esfuerzo,
            aplica: None,
            letra,
            contexto: None,
            sin_contexto: None,
            pide_contexto: false,
        };
        c.cargar(cx);
        c.leer_catalogo(cx);
        c
    }

    pub fn foco(&self, cx: &gpui::App) -> FocusHandle {
        self.editor.read(cx).foco.clone()
    }

    /// Agrega algo a lo que se está escribiendo, sin mandarlo.
    pub fn escribir(&mut self, texto: &str, cx: &mut Context<Self>) {
        self.editor.update(cx, |e, cx| e.insertar(texto, cx));
    }

    pub fn texto(&self, cx: &gpui::App) -> String {
        self.editor.read(cx).texto().to_string()
    }

    pub(super) fn guardar_borrador(&mut self, cx: &mut Context<Self>) {
        self.guarda = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(600)).await;
            this.update(cx, |_, cx| cx.emit(Suceso::Borrador)).ok();
        }));
    }

    /// Lo último que se pidió no salió: el motivo está a la vista.
    pub fn fallado(&self) -> bool {
        self.error.is_some()
    }

    pub fn poner_voz(&mut self, v: Option<Voz>, cx: &mut Context<Self>) {
        if self.voz != v {
            self.voz = v;
            cx.notify();
        }
    }

    /// Con cada aviso del servidor: la sesión como quedó y los permisos que esperan respuesta.
    pub fn refrescar(&mut self, s: &Sesion, cx: &mut Context<Self>) {
        // Por la hora y no por «trabajando»: un turno corto empieza y termina entre dos avisos del servidor.
        let hubo_algo = s.active_at != self.sesion.active_at;
        let otro_modelo = (&s.model, &s.effort) != (&self.sesion.model, &self.sesion.effort);
        self.sesion = s.clone();
        if otro_modelo {
            self.poner_esfuerzos(cx);
        }
        // Le escribieron desde el celular: claude arrancó y acá todavía no se lo está siguiendo.
        if hubo_algo && self.conexion == Conexion::Inactiva {
            self.cargar(cx);
        }
        cx.notify();
    }

    pub fn poner_pedidos(&mut self, todos: &[Permiso], cx: &mut Context<Self>) {
        let suyos: Vec<Permiso> = todos.iter().filter(|p| p.sid == self.sesion.id).cloned().collect();
        if suyos != self.pedidos {
            let habia = self.pedidos.is_empty() != suyos.is_empty();
            self.contestando.retain(|id| suyos.iter().any(|p| p.id == *id));
            self.respuestas.retain(|(id, _), _| suyos.iter().any(|p| p.id == *id));
            self.pedidos = suyos;
            if habia {
                self.rearmar(cx); // con un pedido abierto claude no está escribiendo: espera
            }
            cx.notify();
        }
    }

    pub fn trabajando(&self) -> bool {
        self.conexion != Conexion::Inactiva && !self.estado.mensajes.is_empty() && self.estado.resultado.is_none()
    }

    fn ruta(&self, resto: &str) -> String {
        format!("/api/sessions/{}/{resto}", self.sesion.id)
    }

    // ---------------------------------------------------------------- la línea con el servidor

    /// Trae toda la conversación, la reemplaza de una vez y se queda siguiéndola. Siempre entera: un claude nuevo numera desde el
    /// historial, y seguir desde el número viejo perdería mensajes.
    fn cargar(&mut self, cx: &mut Context<Self>) {
        let (s, id) = (self.serv.clone(), self.sesion.id.clone());
        // Desde ya: si quedara como inactiva, cada aviso del servidor cancelaría esta carga para empezar otra.
        self.conexion = Conexion::Cargando;
        self.linea = Some(cx.spawn(async move |this, cx| {
            let mut fallas = 0;
            loop {
                let (s1, id1) = (s.clone(), id.clone());
                let r = cx.background_executor().spawn(async move { historial(&s1, &id1) }).await;
                let sigue = this.update(cx, |c, cx| match r {
                    Ok((e, viva)) => {
                        c.reemplazar(e);
                        c.error = None;
                        c.conexion = if viva { Conexion::Cargando } else { Conexion::Inactiva };
                        c.rearmar(cx);
                        Some(viva)
                    }
                    Err(e) => {
                        c.conexion = Conexion::Reconectando;
                        // Con la conversación a la vista alcanza con el aviso de que se está reconectando.
                        if c.estado.mensajes.is_empty() {
                            c.error = Some(trf!("No se pudo leer la conversación: {e:#}", "Couldn't read the conversation: {e:#}").into());
                        }
                        cx.notify();
                        None
                    }
                });
                match sigue {
                    Ok(Some(true)) => {}
                    Ok(None) => {
                        espera(cx, &mut fallas).await;
                        continue;
                    }
                    _ => return, // claude no corre, o el chat ya no está
                }
                loop {
                    let Ok(desde) = this.read_with(cx, |c, _| c.estado.ultimo) else {
                        return;
                    };
                    let (tx, mut rx) = mpsc::unbounded();
                    let red = cx.background_executor().spawn(seguir(s.clone(), id.clone(), desde, tx));
                    while let Some(p) = rx.next().await {
                        // Todo lo que ya llegó se aplica junto y se dibuja una vez.
                        let mut pasos = vec![p];
                        while let Ok(p) = rx.try_recv() {
                            pasos.push(p);
                        }
                        fallas = 0;
                        if this.update(cx, |c, cx| c.recibir(pasos, cx)).is_err() {
                            return;
                        }
                        cx.background_executor().timer(Duration::from_millis(12)).await;
                    }
                    match red.await {
                        Cierre::Atrasada => continue,
                        Cierre::Fin => {
                            this.update(cx, |c, cx| {
                                c.conexion = Conexion::Inactiva;
                                c.rearmar(cx);
                            })
                            .ok();
                            return;
                        }
                        Cierre::Recargar => break,
                        Cierre::Caida => {
                            let avisa = |c: &mut Self, cx: &mut Context<Self>| {
                                c.conexion = Conexion::Reconectando;
                                cx.notify();
                            };
                            if this.update(cx, avisa).is_err() {
                                return;
                            }
                            espera(cx, &mut fallas).await;
                            break;
                        }
                    }
                }
            }
        }));
    }

    fn reemplazar(&mut self, e: Estado) {
        // Un claude nuevo puede numerar distinto. Si ya no son los mismos mensajes, lo desplegado y lo seleccionado apuntaría a otros.
        let mismos = self.estado.mensajes.len() <= e.mensajes.len()
            && self
                .estado
                .mensajes
                .iter()
                .zip(&e.mensajes)
                .all(|(a, b)| (a.id, a.mio) == (b.id, b.mio));
        if !mismos {
            self.abiertos.clear();
            self.desplegadas.clear();
            self.enteras.clear();
            self.marca.limpiar();
        }
        self.leido.clear();
        self.resumenes.clear();
        self.lista.remeasure();
        self.estado = e;
    }

    fn recibir(&mut self, pasos: Vec<Paso>, cx: &mut Context<Self>) {
        for p in pasos {
            match p {
                Paso::Abierta => self.conexion = Conexion::Abierta,
                Paso::Evento(e) => self.estado.aplicar(&e),
            }
        }
        self.rearmar(cx);
        if self.contexto.is_none() && self.sin_contexto.is_none() && self.estado.usados > 0 {
            self.pedir_contexto(cx); // el tope real, que puede ser menor que la ventana, solo lo sabe claude
        }
    }

    /// El puntito de «Trabajando» late cada tanto y no en cada cuadro: con la conversación a la vista, animarlo gastaría de más.
    fn latir(&mut self, cx: &mut Context<Self>) {
        if !self.trabajando() {
            self.latido = None;
        } else if self.latido.is_none() {
            self.latido = Some(cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(Duration::from_millis(600)).await;
                    let r = this.update(cx, |c, cx| {
                        c.late = !c.late;
                        cx.notify();
                    });
                    if r.is_err() {
                        return;
                    }
                }
            }));
        }
    }

    // ---------------------------------------------------------------- acciones

    /// Un pedido que no devuelve nada; si falla, el motivo queda arriba de la caja.
    fn pedir(&mut self, ruta: String, cuerpo: Value, cx: &mut Context<Self>) {
        let s = self.serv.clone();
        let t = cx.background_executor().spawn(async move { s.enviar("POST", &ruta, cuerpo) });
        cx.spawn(async move |this, cx| {
            if let Err(e) = t.await {
                this.update(cx, |c, cx| c.fallo(trf!("No se pudo: {e:#}", "That didn't work: {e:#}"), cx))
                    .ok();
            }
        })
        .detach();
    }

    fn fallo(&mut self, texto: String, cx: &mut Context<Self>) {
        self.error = Some(texto.into());
        cx.notify();
    }

    pub fn enviar(&mut self, cx: &mut Context<Self>) {
        let vacio = self.editor.read(cx).texto().trim().is_empty() && self.adjuntos.is_empty();
        if vacio || self.barra.subiendo > 0 || self.conexion == Conexion::Cargando {
            return;
        }
        let texto = self.editor.update(cx, |e, cx| e.vaciar(cx));
        let van = std::mem::take(&mut self.adjuntos);
        (self.error, self.nota, self.corte) = (None, None, false);
        self.lista.set_follow_mode(FollowMode::Tail);
        let nombres: Vec<&str> = van.iter().map(|a| a.nombre.as_str()).collect();
        let (s, ruta, cuerpo) = (
            self.serv.clone(),
            self.ruta("convo/send"),
            json!({"text": texto.trim(), "images": nombres}),
        );
        let t = cx.background_executor().spawn(async move { s.enviar("POST", &ruta, cuerpo) });
        cx.spawn(async move |this, cx| {
            let r = t.await;
            this.update(cx, |c, cx| match r {
                Ok(()) => {
                    c.numero = if c.adjuntos.is_empty() { 0 } else { c.numero };
                    // Claude estaba apagado y este mensaje lo arrancó: hay que engancharse.
                    if c.conexion != Conexion::Abierta {
                        c.cargar(cx);
                    }
                }
                Err(e) => {
                    // No salió: el mensaje vuelve a la caja, sin pisar lo que se haya escrito mientras tanto.
                    c.editor.update(cx, |ed, cx| {
                        let nuevo = ed.texto().to_string();
                        ed.poner(if nuevo.is_empty() { texto } else { format!("{texto}\n{nuevo}") }, cx)
                    });
                    c.adjuntos.splice(0..0, van);
                    c.fallo(trf!("No se pudo mandar: {e:#}", "Couldn't send it: {e:#}"), cx);
                }
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn parar(&mut self, cx: &mut Context<Self>) {
        self.corte = true;
        self.pedir(self.ruta("convo/interrupt"), json!({}), cx);
        cx.notify();
    }

    /// Las teclas que no se quedó el editor, y las que valen con algo desplegado.
    fn antes_de_tecla(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let (k, m) = (e.keystroke.key.as_str(), &e.keystroke.modifiers);
        let sin_componer = !self.editor.read(cx).componiendo();
        let atendida = if k == "escape" && self.grande.take().is_some() {
            true
        } else if self.capa.is_some() {
            self.tecla_capa(k, window, cx)
        } else if self.barra_abierta(cx) && sin_componer {
            self.tecla_barra(k, m.shift, cx)
        } else {
            false
        };
        let atendida = atendida
            || match k {
                "c" if m.control && self.hay_seleccion() && !self.editor.read(cx).hay_seleccion() => {
                    self.copiar(cx);
                    true
                }
                "=" | "+" if m.control => self.agrandar(1., cx),
                "-" if m.control => self.agrandar(-1., cx),
                "0" if m.control => self.agrandar(0., cx),
                "pageup" => self.pagina(-0.9, cx),
                "pagedown" => self.pagina(0.9, cx),
                "enter" if !m.shift && !m.control && !m.alt && sin_componer => {
                    if self.voz.as_ref().is_some_and(Voz::toma_enter) {
                        cx.emit(Suceso::Dictar(Dictar::Mandar));
                    } else {
                        self.enviar(cx);
                    }
                    true
                }
                "enter" if m.control && !e.is_held => self.permitir_primero(cx),
                "escape" if self.hay_seleccion() => {
                    self.marca.limpiar();
                    true
                }
                "escape" if self.trabajando() && sin_componer => {
                    self.parar(cx);
                    true
                }
                _ => false,
            };
        if atendida {
            cx.stop_propagation();
            cx.notify();
        }
    }
}

impl Render for Chat {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let hilo = self.hilo(window, cx).into_any_element();
        let permisos = self.permisos(window, cx);
        let caja = self.caja(window, cx).into_any_element();
        div()
            .id("chat")
            .size_full()
            .flex()
            .flex_col()
            .capture_key_down(cx.listener(Self::antes_de_tecla))
            .drag_over::<ExternalPaths>(|d, _, _, cx| d.bg(cx.global::<Tema>().encima))
            .on_drop(cx.listener(|c, p: &ExternalPaths, _, cx| c.soltar(p.paths().to_vec(), cx)))
            .relative()
            .child(hilo)
            .children(permisos)
            .child(caja)
            .children(self.agrandada(cx))
    }
}

/// Espera cada vez más, hasta 8 segundos: si el servidor se cayó no tiene sentido insistirle.
async fn espera(cx: &mut gpui::AsyncApp, fallas: &mut u32) {
    let ms = (500u64 << (*fallas).min(4)).min(8000);
    *fallas += 1;
    cx.background_executor().timer(Duration::from_millis(ms)).await;
}
