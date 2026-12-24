//! Una terminal abierta: la pantalla (alacritty_terminal), su conexión con el servidor, el teclado y el mouse.
use std::{
    cell::RefCell,
    rc::Rc,
    time::{Duration, Instant},
};

use alacritty_terminal::{
    event::{Event, EventListener, WindowSize},
    grid::{Dimensions, Scroll},
    index::{Column, Line, Point as Celda, Side},
    selection::{Selection, SelectionType},
    term::{self, Term, TermMode, cell::Flags},
    vte::ansi::Processor,
};
use futures::{
    StreamExt,
    channel::mpsc::{self, UnboundedReceiver, UnboundedSender},
};
use gpui::{
    App, Bounds, ClipboardEntry, Context, EventEmitter, FocusHandle, Focusable, Image, InputHandler, InteractiveElement, IntoElement,
    KeyDownEvent, Modifiers, MouseButton, ParentElement, Pixels, Point, Render, ScrollEvent, Size, Styled, Task, UTF16Selection, Window,
    div, point, px, size,
};
use serde::Deserialize;
use serde_json::json;

use crate::{
    api::{Servidor, Sesion},
    conexion::{Entrada, enlace},
    elemento::Pantalla,
    enlaces::{self, Cosa, Enlace},
    local, portapapeles, remoto,
    tema::Tema,
    tty7::teclas::{KeyFlags, keystroke_to_bytes},
};

/// Lo que el servidor guarda de cada terminal (`ScrollbackBytes`). Una repetición de este largo está cortada al principio.
const GUARDADO: usize = 1 << 20;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Tam {
    pub cols: usize,
    pub filas: usize,
}
impl Dimensions for Tam {
    fn total_lines(&self) -> usize {
        self.filas
    }
    fn screen_lines(&self) -> usize {
        self.filas
    }
    fn columns(&self) -> usize {
        self.cols
    }
}

/// Junta lo que la terminal quiere avisar mientras procesa; se atiende después, ya sin tenerla prestada.
#[derive(Clone, Default)]
pub struct Oyente(Rc<RefCell<Vec<Event>>>);
impl EventListener for Oyente {
    fn send_event(&self, e: Event) {
        self.0.borrow_mut().push(e);
    }
}

#[derive(Deserialize)]
struct Control {
    t: String,
    #[serde(default)]
    rows: usize,
    #[serde(default)]
    cols: usize,
    #[serde(default)]
    mine: bool,
}

/// En qué momento de la conexión está. Mientras el servidor repite lo guardado no se cambia el tamaño (la salida se generó con el
/// anterior) ni se contesta nada: las preguntas viejas de un programa llegarían a claude como si alguien las tecleara.
#[derive(PartialEq)]
enum Fase {
    EsperaTam,
    EsperaRepeticion,
    Lista,
}

pub struct Terminal {
    pub term: Term<Oyente>,
    parser: Processor,
    oyente: Oyente,
    salida: mpsc::UnboundedSender<String>,
    pub foco: FocusHandle,
    fase: Fase,
    conexiones: usize,
    pedido: Option<Tam>,
    ajena: bool,   // otra ventana fijó el tamaño: manda ella hasta que se use esta
    cortada: bool, // la repetición no trajo todo: hay que pedir que se redibuje
    pub geo: Bounds<Pixels>,
    pub celda: Size<Pixels>,
    pub marcado: String, // texto a medio componer (tecla muerta, IME)
    rueda: f32,
    arrastra: bool,
    movio: bool,
    boton: Option<(u8, Celda<usize>)>, // botón que se le está informando al programa
    pub enlace: Option<Enlace>,
    toque: Option<Instant>,        // desde cuándo se cuenta el parpadeo; nada si no tiene el foco
    latido: Option<Task<()>>,      // el próximo cambio del cursor
    suya: Option<Suya>,            // None: un shell de esta máquina
    arrastrado: Option<Selection>, // lo que se va marcando mientras el mouse lo maneja claude
    elegido: Option<String>,       // y lo que quedó marcado al soltar
    _tareas: Vec<Task<()>>,
}

/// La sesión del servidor que se ve en esta terminal.
struct Suya {
    serv: Servidor,
    id: String,
    claude: bool,
}

#[derive(Deserialize)]
struct Subida {
    path: String,
}

const LATIDO: Duration = Duration::from_millis(530);
const LATE: Duration = Duration::from_secs(15); // después queda fijo: nadie lo está mirando y cada cambio redibuja la ventana

/// A tanto del último toque, si el cursor se ve y cuánto falta para que cambie.
fn fase_del_cursor(pasado: Duration) -> (bool, Option<Duration>) {
    if pasado >= LATE {
        return (true, None);
    }
    let n = pasado.as_millis() / LATIDO.as_millis();
    let falta = LATIDO * (n as u32 + 1) - pasado;
    (n.is_multiple_of(2), Some(falta))
}

fn configuracion(cx: &App) -> term::Config {
    term::Config {
        scrolling_history: cx.global::<Tema>().historial,
        ..Default::default()
    }
}

/// Se tocó algo que la ventana sabe atender: abre las URL y arma los menús, que la terminal no conoce.
#[derive(Clone)]
pub enum Toque {
    Abrir {
        cosa: Cosa,
        pistas: Vec<String>,
        donde: Point<Pixels>,
    },
    /// Clic derecho, con la URL o la ruta que haya abajo del mouse.
    Menu {
        cosa: Option<Cosa>,
        pistas: Vec<String>,
        donde: Point<Pixels>,
    },
    /// Algo falló y hay que contarlo.
    Aviso(String),
}
impl EventEmitter<Toque> for Terminal {}

/// El programa de una terminal local terminó. Una del servidor no lo emite: se reconecta sola.
pub struct Fin;
impl EventEmitter<Fin> for Terminal {}

impl Terminal {
    /// La terminal de una sesión del servidor.
    pub fn remota(serv: Servidor, s: &Sesion, cx: &mut Context<Self>) -> Self {
        let ruta = format!("/ws/term/{}", s.id);
        let suya = Suya {
            serv: serv.clone(),
            id: s.id.clone(),
            claude: s.kind == "claude",
        };
        Self {
            suya: Some(suya),
            ..Self::con(|tx, rx| enlace(serv, ruta, tx, rx), cx)
        }
    }

    /// Un shell de esta máquina en esa carpeta.
    pub fn local(carpeta: String, cx: &mut Context<Self>) -> Self {
        Self::con(|tx, rx| local::shell(carpeta, tx, rx), cx)
    }

    fn con<F: Future<Output = ()> + Send + 'static>(
        conectar: impl FnOnce(UnboundedSender<Entrada>, UnboundedReceiver<String>) -> F,
        cx: &mut Context<Self>,
    ) -> Self {
        let (tx, mut entrada) = mpsc::unbounded();
        let (salida, rx) = mpsc::unbounded();
        let red = cx.background_executor().spawn(conectar(tx, rx));
        let lee = cx.spawn(async move |this, cx| {
            while let Some(e) = entrada.next().await {
                // Se juntan todos los mensajes que ya llegaron y se dibuja una sola vez.
                let mut bytes = 0;
                let vivo = this.update(cx, |t, cx| {
                    let mut e = Some(e);
                    while let Some(m) = e.take() {
                        bytes += t.recibir(m, cx);
                        if bytes < 512 * 1024 {
                            e = entrada.try_recv().ok();
                        }
                    }
                    cx.notify();
                });
                if vivo.is_err() {
                    return;
                }
                if bytes > 64 * 1024 {
                    // Con una catarata de salida se deja respirar a la ventana: que pueda dibujar y atender teclas.
                    cx.background_executor().timer(Duration::from_millis(4)).await;
                }
            }
            this.update(cx, |_, cx| cx.emit(Fin)).ok();
        });
        let oyente = Oyente::default();
        Self {
            term: Term::new(configuracion(cx), &Tam { cols: 80, filas: 24 }, oyente.clone()),
            parser: Processor::new(),
            oyente,
            salida,
            foco: cx.focus_handle(),
            fase: Fase::EsperaTam,
            conexiones: 0,
            pedido: None,
            ajena: false,
            cortada: false,
            geo: Bounds::default(),
            celda: size(px(8.), px(16.)),
            marcado: String::new(),
            rueda: 0.,
            arrastra: false,
            movio: false,
            boton: None,
            enlace: None,
            toque: None,
            latido: None,
            suya: None,
            arrastrado: None,
            elegido: None,
            _tareas: vec![red, lee],
        }
    }

    pub fn lista(&self) -> bool {
        self.fase == Fase::Lista
    }

    fn recibir(&mut self, e: Entrada, cx: &mut Context<Self>) -> usize {
        match e {
            Entrada::Abierta => {
                self.fase = Fase::EsperaTam;
                self.conexiones += 1;
                0
            }
            Entrada::Texto(t) => {
                if let Ok(c) = serde_json::from_str::<Control>(&t)
                    && c.t == "size"
                {
                    self.tamano_del_servidor(c, cx);
                }
                0
            }
            Entrada::Datos(d) => {
                self.parser.advance(&mut self.term, &d);
                if self.fase == Fase::EsperaRepeticion {
                    self.cortada = d.len() >= GUARDADO;
                    self.oyente.0.borrow_mut().clear();
                    self.fase = Fase::Lista;
                } else {
                    self.atender(cx);
                }
                d.len()
            }
        }
    }

    fn tamano_del_servidor(&mut self, c: Control, cx: &mut Context<Self>) {
        let tam = Tam {
            cols: c.cols.max(2),
            filas: c.rows.max(1),
        };
        if self.fase == Fase::EsperaTam {
            self.term = Term::new(configuracion(cx), &tam, self.oyente.clone());
            self.parser = Processor::new();
            self.oyente.0.borrow_mut().clear();
            self.pedido = None;
            self.ajena = false;
            self.cortada = false;
            self.fase = Fase::EsperaRepeticion;
            // Una sesión sin nada guardado no manda repetición: pasado este rato se da por lista igual.
            let esta = self.conexiones;
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(Duration::from_millis(150)).await;
                this.update(cx, |t, cx| {
                    if t.conexiones == esta && t.fase == Fase::EsperaRepeticion {
                        t.fase = Fase::Lista;
                        cx.notify();
                    }
                })
                .ok();
            })
            .detach();
        } else if c.mine {
            // Confirmación de lo pedido. Si no es lo último (se está arrastrando el borde), es un aviso viejo.
            if self.pedido == Some(tam) {
                self.ajena = false;
                self.term.resize(tam);
            }
        } else {
            self.ajena = true;
            self.term.resize(tam);
        }
    }

    /// Lo llama el dibujo cuando sabe cuántas celdas entran.
    pub fn ajustar(&mut self, tam: Tam, cx: &mut Context<Self>) {
        if self.fase != Fase::Lista || self.ajena || tam.filas < 2 || tam.cols < 10 || self.pedido == Some(tam) {
            return;
        }
        self.pedido = Some(tam);
        self.term.resize(tam);
        if std::mem::take(&mut self.cortada) {
            self.redibujar(tam, cx);
        } else {
            self.pedir_tamano(tam.cols, tam.filas);
        }
    }

    fn pedir_tamano(&self, cols: usize, filas: usize) {
        self.mandar(json!({"t": "r", "cols": cols, "rows": filas}).to_string());
    }

    /// Un programa manda solo lo que cambia: lo que dibujó antes de lo guardado no está en la repetición y falta en la pantalla. No hay
    /// un pedido de «dibujate de nuevo», pero todos lo hacen cuando cambia el ancho: se pide una columna menos y enseguida el de verdad.
    fn redibujar(&self, tam: Tam, cx: &mut Context<Self>) {
        self.pedir_tamano(tam.cols - 1, tam.filas);
        let esta = self.conexiones;
        cx.spawn(async move |this, cx| {
            // Seguidos, el programa vería solo el último y creería que no cambió nada.
            cx.background_executor().timer(Duration::from_millis(250)).await;
            this.update(cx, |t, _| {
                if let Some(p) = t.pedido.filter(|_| t.conexiones == esta && !t.ajena) {
                    t.pedir_tamano(p.cols, p.filas);
                }
            })
            .ok();
        })
        .detach();
    }

    /// Si en este cuadro el cursor se dibuja. Deja pedido el próximo cambio, así que sin foco o con el parpadeo apagado no hay ningún
    /// reloj andando.
    pub fn latir(&mut self, parpadea: bool, cx: &mut Context<Self>) -> bool {
        if !parpadea {
            (self.toque, self.latido) = (None, None);
            return true;
        }
        let pasado = self.toque.get_or_insert_with(Instant::now).elapsed();
        let (se_ve, falta) = fase_del_cursor(pasado);
        self.latido = falta.map(|falta| {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(falta).await;
                this.update(cx, |_, cx| cx.notify()).ok();
            })
        });
        se_ve
    }

    /// Usar esta ventana (tecla, clic o foco) le devuelve el mando del tamaño.
    pub fn reclamar(&mut self, cx: &mut Context<Self>) {
        if self.ajena {
            self.ajena = false;
            self.pedido = None;
            cx.notify();
        }
    }

    fn mandar(&self, m: String) {
        self.salida.unbounded_send(m).ok();
    }

    fn escribir(&self, texto: &str) {
        if self.fase == Fase::Lista {
            self.mandar(json!({"t": "i", "d": texto}).to_string());
        }
    }

    fn atender(&mut self, cx: &mut Context<Self>) {
        let eventos = std::mem::take(&mut *self.oyente.0.borrow_mut());
        for e in eventos {
            match e {
                Event::PtyWrite(s) => self.escribir(&s),
                Event::ColorRequest(i, f) => {
                    let c = cx.global::<Tema>().indice(i, self.term.colors());
                    self.escribir(&f(c));
                }
                Event::TextAreaSizeRequest(f) => self.escribir(&f(WindowSize {
                    num_lines: self.term.screen_lines() as u16,
                    num_cols: self.term.columns() as u16,
                    cell_width: self.celda.width.as_f32() as u16,
                    cell_height: self.celda.height.as_f32() as u16,
                })),
                Event::ClipboardStore(_, s) => crate::portapapeles::copiar(s, cx),
                _ => {}
            }
        }
    }

    // ---------------------------------------------------------------- teclado

    /// Texto ya compuesto por el sistema: letras, acentos con tecla muerta, ñ, AltGr.
    pub fn teclear(&mut self, texto: &str, cx: &mut Context<Self>) {
        self.toque = None; // mientras se escribe el cursor queda fijo
        self.marcado.clear();
        self.elegido = None;
        self.term.selection = None;
        self.term.scroll_display(Scroll::Bottom);
        self.escribir(texto);
        cx.notify();
    }

    pub fn tecla(&mut self, e: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.reclamar(cx);
        let (k, m) = (e.keystroke.key.as_str(), &e.keystroke.modifiers);
        let solo_ctrl = m.control && !m.shift && !m.alt && !m.platform;
        let ctrl_shift = m.control && m.shift && !m.alt && !m.platform;
        let solo_shift = m.shift && !m.control && !m.alt && !m.platform;
        match k {
            "c" if ctrl_shift => self.copiar(cx),
            "insert" if solo_ctrl => self.copiar(cx),
            "c" if solo_ctrl && self.hay_seleccion() => {
                self.copiar(cx);
                self.term.selection = None;
                self.elegido = None;
            }
            // También Ctrl+V: es lo que manda el «pegar» del escritorio (Super+V en Omarchy) a una ventana que no conoce como terminal.
            "v" if ctrl_shift || solo_ctrl => self.pegar(cx),
            "insert" if solo_shift => self.pegar(cx),
            "pageup" if solo_shift => self.term.scroll_display(Scroll::PageUp),
            "pagedown" if solo_shift => self.term.scroll_display(Scroll::PageDown),
            // Salto de línea en el mensaje: claude toma ESC + CR como «nueva línea» y un CR solo como «enviar».
            "enter" if solo_shift => self.teclear("\x1b\r", cx),
            _ => {
                let imprime = e
                    .keystroke
                    .key_char
                    .as_deref()
                    .is_some_and(|c| c.chars().all(|c| !c.is_control()) && !c.is_empty());
                if imprime && !m.control && !m.alt && !m.platform {
                    return; // lo entrega el sistema por EntradaTexto, una sola vez y ya compuesto
                }
                let Some(b) = keystroke_to_bytes(&e.keystroke, KeyFlags::from_mode(self.term.mode())) else {
                    return;
                };
                self.teclear(&String::from_utf8_lossy(&b), cx);
            }
        }
        cx.stop_propagation();
        cx.notify();
    }

    pub fn hay_seleccion(&self) -> bool {
        self.seleccionado().is_some()
    }

    /// Lo marcado acá o, si no hay, lo que se marcó dentro de claude.
    fn seleccionado(&self) -> Option<String> {
        let propio = self.term.selection_to_string().filter(|s| !s.is_empty());
        propio.map(|s| sin_barra(&s)).or_else(|| self.elegido.clone())
    }

    pub fn copiar(&mut self, cx: &mut Context<Self>) {
        if let Some(s) = self.seleccionado() {
            crate::portapapeles::copiar(s, cx);
        }
    }

    pub fn pegar(&mut self, cx: &mut Context<Self>) {
        let item = cx.read_from_clipboard();
        if let Some(t) = item.as_ref().and_then(|i| i.text()).filter(|t| !t.is_empty()) {
            return self.pegar_texto(&t, cx);
        }
        let imagen = item.into_iter().flat_map(|i| i.into_entries()).find_map(|e| match e {
            ClipboardEntry::Image(i) => Some(i),
            _ => None,
        });
        match imagen {
            Some(i) if remoto::otra().is_some() && self.suya.is_some() => self.pegar_imagen(i, cx),
            // Con Ctrl+V claude lee la imagen del portapapeles por su cuenta y la adjunta.
            _ => self.teclear("\x16", cx),
        }
    }

    /// Claude corre en la otra PC y no ve el portapapeles de esta: la imagen se manda y se escribe su ruta, que claude adjunta igual.
    fn pegar_imagen(&mut self, i: Image, cx: &mut Context<Self>) {
        let Some(s) = &self.suya else { return };
        let (serv, ruta) = (s.serv.clone(), format!("/api/sessions/{}/image", s.id));
        let t = cx
            .background_executor()
            .spawn(async move { serv.subir::<Subida>(&ruta, i.format.mime_type(), &i.bytes) });
        cx.spawn(async move |this, cx| {
            let r = t.await;
            this.update(cx, |t, cx| match r {
                Ok(r) => t.pegar_texto(&format!("{} ", r.path), cx),
                Err(e) => cx.emit(Toque::Aviso(trf!(
                    "No se pudo pegar la imagen: {e:#}",
                    "Couldn't paste the image: {e:#}"
                ))),
            })
            .ok();
        })
        .detach();
    }

    pub fn seleccionar_todo(&mut self, cx: &mut Context<Self>) {
        let (a, b) = (self.term.topmost_line(), self.term.bottommost_line());
        let mut s = Selection::new(SelectionType::Simple, Celda::new(a, Column(0)), Side::Left);
        s.update(Celda::new(b, self.term.last_column()), Side::Right);
        self.term.selection = Some(s);
        cx.notify();
    }

    /// Borra lo que ya se fue de la pantalla. Lo que se ve es del programa: borrarlo de este lado los dejaría mostrando cosas distintas.
    pub fn olvidar(&mut self, cx: &mut Context<Self>) {
        self.term.selection = None;
        self.term.scroll_display(Scroll::Bottom);
        self.term.grid_mut().clear_history();
        cx.notify();
    }

    fn pistas(&self, e: &Enlace) -> Vec<String> {
        match e.cosa {
            Cosa::Ruta { .. } => enlaces::pistas(&self.term, e.desde),
            Cosa::Web(_) => vec![],
        }
    }

    pub fn pegar_texto(&mut self, texto: &str, cx: &mut Context<Self>) {
        let t = preparar_pegado(texto, self.term.mode().contains(TermMode::BRACKETED_PASTE));
        self.teclear(&t, cx);
    }

    // ---------------------------------------------------------------- mouse

    /// La celda bajo el mouse, con la misma medida con la que se dibuja: por eso el clic cae siempre donde se ve.
    fn celda_en(&self, p: Point<Pixels>) -> (Celda<usize>, Side) {
        let x = ((p.x - self.geo.origin.x) / self.celda.width).max(0.);
        let y = ((p.y - self.geo.origin.y) / self.celda.height).max(0.);
        let col = (x as usize).min(self.term.columns() - 1);
        let lado = if x.fract() < 0.5 && x < self.term.columns() as f32 {
            Side::Left
        } else {
            Side::Right
        };
        (Celda::new((y as usize).min(self.term.screen_lines() - 1), Column(col)), lado)
    }

    fn en_historial(&self, c: Celda<usize>) -> Celda {
        term::viewport_to_point(self.term.grid().display_offset(), c)
    }

    /// El programa pidió el mouse, salvo que se apriete Shift, que siempre selecciona.
    fn informa(&self, m: &Modifiers) -> bool {
        self.term.mode().intersects(TermMode::MOUSE_MODE) && !m.shift
    }

    fn informar(&self, boton: u8, c: Celda<usize>, m: &Modifiers, suelta: bool) {
        let b = boton + if m.alt { 8 } else { 0 } + if m.control { 16 } else { 0 };
        let (col, fila) = (c.column.0 + 1, c.line + 1);
        if self.term.mode().contains(TermMode::SGR_MOUSE) {
            self.escribir(&format!("\x1b[<{b};{col};{fila}{}", if suelta { 'm' } else { 'M' }));
        } else if col < 95 && fila < 95 {
            // El formato viejo mete la posición en un byte; más allá de 95 no entra en ASCII.
            let b = if suelta { 3 } else { b };
            self.escribir(&format!(
                "\x1b[M{}{}{}",
                (32 + b) as char,
                (32 + col as u8) as char,
                (32 + fila as u8) as char
            ));
        }
    }

    pub fn aprieta(&mut self, boton: MouseButton, p: Point<Pixels>, clics: usize, m: &Modifiers, cx: &mut Context<Self>) {
        self.reclamar(cx);
        let (c, lado) = self.celda_en(p);
        self.movio = false;
        if boton != MouseButton::Right {
            self.elegido = None;
        }
        // El clic derecho es siempre el menú, también si el programa pidió el mouse: claude no lo usa y acá hace falta.
        if boton == MouseButton::Right {
            let e = enlaces::en(&self.term, self.en_historial(c));
            let pistas = e.as_ref().map(|e| self.pistas(e)).unwrap_or_default();
            let cosa = e.map(|e| e.cosa);
            cx.emit(Toque::Menu { cosa, pistas, donde: p });
            return;
        }
        let n = match boton {
            MouseButton::Left => 0,
            MouseButton::Middle => 1,
            _ => return,
        };
        let tipo = match clics {
            1 => SelectionType::Simple,
            2 => SelectionType::Semantic,
            _ => SelectionType::Lines,
        };
        let marca = Selection::new(tipo, self.en_historial(c), lado);
        if self.informa(m) {
            self.boton = Some((n, c));
            self.informar(n, c, m, false);
            // Claude dibuja la selección y copia él, en la PC donde corre. Se sigue también acá, para tener el texto de este lado.
            // Solo con claude: en otro programa arrastrar puede no ser seleccionar.
            if n == 0 && self.suya.as_ref().is_some_and(|s| s.claude) {
                self.arrastrado = Some(marca);
            }
        } else if n == 0 {
            self.term.selection = Some(marca);
            self.arrastra = true;
        } else if n == 1
            && let Some(t) = portapapeles::seleccionado(cx)
        {
            self.pegar_texto(&t, cx);
        }
        cx.notify();
    }

    pub fn mueve(&mut self, p: Point<Pixels>, m: &Modifiers, encima: bool, cx: &mut Context<Self>) {
        let (c, lado) = self.celda_en(p);
        let donde = self.en_historial(c);
        if let Some(a) = &mut self.arrastrado {
            a.update(donde, lado);
        }
        if let Some((n, antes)) = self.boton {
            if antes != c {
                self.movio = true;
                self.boton = Some((n, c));
                if self.term.mode().intersects(TermMode::MOUSE_DRAG | TermMode::MOUSE_MOTION) {
                    self.informar(n + 32, c, m, false);
                }
            }
        } else if self.arrastra {
            if p.y < self.geo.top() {
                self.term.scroll_display(Scroll::Delta(1));
            } else if p.y > self.geo.bottom() {
                self.term.scroll_display(Scroll::Delta(-1));
            }
            let donde = self.en_historial(c);
            if let Some(s) = &mut self.term.selection {
                s.update(donde, lado);
            }
            self.movio = true;
            cx.notify();
        } else {
            let e = if encima {
                enlaces::en(&self.term, self.en_historial(c))
            } else {
                None
            };
            if e != self.enlace {
                self.enlace = e;
                cx.notify();
            }
        }
    }

    pub fn suelta(&mut self, p: Point<Pixels>, clics: usize, m: &Modifiers, cx: &mut Context<Self>) {
        let (c, _) = self.celda_en(p);
        // Antes de avisarle a claude que se soltó: al enterarse puede redibujar.
        if let Some(a) = self.arrastrado.take()
            && (self.movio || clics > 1)
        {
            self.elegido = texto_de(&mut self.term, a);
            if let Some(t) = &self.elegido
                && remoto::otra().is_some()
            {
                crate::portapapeles::copiar(t.clone(), cx);
            }
        }
        let era = self.boton.take().map(|(n, _)| n);
        if let Some(n) = era {
            self.informar(n, c, m, true);
        }
        let izquierdo = std::mem::take(&mut self.arrastra) || era == Some(0);
        if izquierdo && !self.movio && clics == 1 {
            self.term.selection = None;
            if let Some(e) = enlaces::en(&self.term, self.en_historial(c)) {
                let pistas = self.pistas(&e);
                cx.emit(Toque::Abrir {
                    cosa: e.cosa,
                    pistas,
                    donde: p,
                });
            }
        } else if izquierdo && let Some(s) = self.term.selection_to_string().filter(|s| !s.is_empty()) {
            portapapeles::seleccionar(sin_barra(&s), cx);
        }
        cx.notify();
    }

    pub fn rueda(&mut self, e: &ScrollEvent, cx: &mut Context<Self>) {
        // Se acumulan las fracciones: con el touchpad cada evento mueve menos de una línea.
        self.rueda += e.delta.pixel_delta(self.celda.height).y / self.celda.height;
        let lineas = self.rueda.trunc() as i32;
        self.rueda -= lineas as f32;
        if lineas == 0 {
            return;
        }
        if self.informa(&e.modifiers) {
            let (c, _) = self.celda_en(e.position);
            for _ in 0..lineas.abs() {
                self.informar(if lineas > 0 { 64 } else { 65 }, c, &e.modifiers, false);
            }
        } else if self.term.mode().contains(TermMode::ALT_SCREEN | TermMode::ALTERNATE_SCROLL) {
            let app = self.term.mode().contains(TermMode::APP_CURSOR);
            let t = format!("\x1b{}{}", if app { 'O' } else { '[' }, if lineas > 0 { 'A' } else { 'B' });
            self.escribir(&t.repeat(lineas.unsigned_abs() as usize));
        } else {
            self.term.scroll_display(Scroll::Delta(lineas));
        }
        cx.notify();
    }
}

/// Saca lo que podría hacer que el texto pegado se escape del modo «pegado» y normaliza los saltos de línea.
fn preparar_pegado(texto: &str, entre_marcas: bool) -> String {
    let t = texto.replace("\r\n", "\r").replace('\n', "\r").replace('\x1b', "");
    if entre_marcas { format!("\x1b[200~{t}\x1b[201~") } else { t }
}

/// El texto que abarca esa selección, sin tocar la que haya puesta.
fn texto_de<T: EventListener>(term: &mut Term<T>, s: Selection) -> Option<String> {
    let puesta = term.selection.replace(s);
    let t = term.selection_to_string();
    term.selection = puesta;
    t.map(|t| sin_barra(&t)).filter(|t| !t.trim().is_empty())
}

/// Si todas las líneas copiadas arrancan con la barra que claude pone al costado de una cita, se la saca.
fn sin_barra(texto: &str) -> String {
    let limpia = |l: &str| {
        let r = l.trim_start();
        let r = r.strip_prefix(['│', '┃', '▎', '▏'])?;
        Some(r.strip_prefix(' ').unwrap_or(r).to_string())
    };
    let mut con = texto.lines().filter(|l| !l.trim().is_empty()).peekable();
    if con.peek().is_some() && con.all(|l| limpia(l).is_some()) {
        texto.lines().map(|l| limpia(l).unwrap_or_default()).collect::<Vec<_>>().join("\n")
    } else {
        texto.to_string()
    }
}

impl Focusable for Terminal {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.foco.clone()
    }
}

impl Render for Terminal {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .track_focus(&self.foco)
            .on_key_down(cx.listener(Self::tecla))
            .child(Pantalla(cx.entity()))
    }
}

/// Por acá entra el texto que compone el sistema. La terminal no es un documento: solo importa lo que se inserta.
pub struct EntradaTexto {
    pub vista: gpui::Entity<Terminal>,
    pub cursor: Bounds<Pixels>,
}

type Rango = std::ops::Range<usize>;
impl InputHandler for EntradaTexto {
    fn selected_text_range(&mut self, _: bool, _: &mut Window, _: &mut App) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: 0..0,
            reversed: false,
        })
    }
    fn marked_text_range(&mut self, _: &mut Window, cx: &mut App) -> Option<Rango> {
        let n = self.vista.read(cx).marcado.encode_utf16().count();
        (n > 0).then_some(0..n)
    }
    fn text_for_range(&mut self, _: Rango, _: &mut Option<Rango>, _: &mut Window, _: &mut App) -> Option<String> {
        None
    }
    fn replace_text_in_range(&mut self, _: Option<Rango>, texto: &str, _: &mut Window, cx: &mut App) {
        self.vista.update(cx, |t, cx| t.teclear(texto, cx));
    }
    fn replace_and_mark_text_in_range(&mut self, _: Option<Rango>, texto: &str, _: Option<Rango>, _: &mut Window, cx: &mut App) {
        self.vista.update(cx, |t, cx| {
            t.marcado = texto.to_string();
            cx.notify();
        });
    }
    fn unmark_text(&mut self, _: &mut Window, cx: &mut App) {
        self.vista.update(cx, |t, cx| {
            t.marcado.clear();
            cx.notify();
        });
    }
    fn bounds_for_range(&mut self, r: Rango, _: &mut Window, cx: &mut App) -> Option<Bounds<Pixels>> {
        let ancho = self.vista.read(cx).celda.width;
        Some(self.cursor + point(ancho * r.start as f32, px(0.)))
    }
    fn character_index_for_point(&mut self, _: Point<Pixels>, _: &mut Window, _: &mut App) -> Option<usize> {
        None
    }
    fn apple_press_and_hold_enabled(&mut self) -> bool {
        false
    }
}

/// Recorre hacia atrás y adelante las filas que en realidad son una sola línea cortada por el ancho.
pub fn linea_logica<T>(term: &Term<T>, l: Line) -> (Line, Line) {
    let ultima = Column(term.columns() - 1);
    let sigue = |l: Line| term.grid()[l][ultima].flags.contains(Flags::WRAPLINE);
    let (mut a, mut b) = (l, l);
    while a > term.topmost_line() && l.0 - a.0 < 20 && sigue(a - 1) {
        a -= 1;
    }
    while b < term.bottommost_line() && b.0 - l.0 < 20 && sigue(b) {
        b += 1;
    }
    (a, b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_cursor_parpadea_y_despues_queda_fijo() {
        let ms = Duration::from_millis;
        assert_eq!(fase_del_cursor(ms(0)), (true, Some(ms(530))));
        assert_eq!(fase_del_cursor(ms(530)), (false, Some(ms(530))));
        assert_eq!(fase_del_cursor(ms(1100)), (true, Some(ms(490))));
        assert_eq!(fase_del_cursor(ms(15_000)), (true, None));
    }

    #[test]
    fn el_pegado_no_puede_cerrar_sus_marcas() {
        assert_eq!(preparar_pegado("a\r\nb\nc\x1b[201~d", true), "\x1b[200~a\rb\rc[201~d\x1b[201~");
        assert_eq!(preparar_pegado("ñandú", false), "ñandú");
    }

    #[test]
    fn copiar_saca_la_barra_de_las_citas() {
        assert_eq!(sin_barra("  ▎ hola\n  ▎ chau"), "hola\nchau");
        assert_eq!(sin_barra("▎ hola\nchau"), "▎ hola\nchau");
    }
}
