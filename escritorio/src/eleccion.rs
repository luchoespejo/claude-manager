//! Elegir una de varias cosas que hay que ir a buscar: se ven todas a la vez y, si son muchas, se escribe para encontrarla.
//! No viene nada elegido de entrada: lo que se elige acá suele escribirse en otro lado.
use std::{rc::Rc, sync::Arc, time::Duration};

use anyhow::Result;
use gpui::{
    AppContext, Context, Entity, EventEmitter, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent, ParentElement, Render,
    ScrollHandle, SharedString, StatefulInteractiveElement, Styled, Task, Window, div, prelude::FluentBuilder,
};

use crate::{
    api::Servidor,
    campo::{self, Campo},
    medida::med,
    piezas::{caja, falla},
    selector::Opcion,
    tema::Tema,
    ventana::icono,
};

/// Cambió lo elegido.
pub struct Cambio;

/// Va a buscar las opciones para lo escrito. Corre en un hilo de fondo.
type Traer = Arc<dyn Fn(&Servidor, &str) -> Result<Vec<Opcion>> + Send + Sync>;

const ALTO: f32 = 232.; // fijo: la ventana no salta mientras se escribe
const ALTO_CORTO: f32 = 92.; // cuando se espera una sola, o el porqué de que no haya
const PAUSA: Duration = Duration::from_millis(300);

pub struct Eleccion {
    serv: Servidor,
    foco: FocusHandle,
    campo: Option<Entity<Campo>>,
    opciones: Rc<Vec<Opcion>>,
    elegida: Option<usize>,
    vacio: SharedString,
    con_una: bool,
    error: String,
    traer: Traer,
    carga: Option<Task<()>>,
    rollo: ScrollHandle,
}
impl EventEmitter<Cambio> for Eleccion {}

impl Eleccion {
    pub fn new(
        serv: Servidor,
        vacio: impl Into<SharedString>,
        traer: impl Fn(&Servidor, &str) -> Result<Vec<Opcion>> + Send + Sync + 'static,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut e = Self {
            serv,
            foco: cx.focus_handle().tab_stop(true),
            campo: None,
            opciones: Rc::default(),
            elegida: None,
            vacio: vacio.into(),
            con_una: false,
            error: String::new(),
            traer: Arc::new(traer),
            carga: None,
            rollo: ScrollHandle::new(),
        };
        e.cargar(Duration::ZERO, cx);
        e
    }

    pub fn con_buscador(mut self, guia: &'static str, cx: &mut Context<Self>) -> Self {
        let c = cx.new(|cx| Campo::new(guia, cx));
        cx.subscribe(&c, |e: &mut Self, _, _: &campo::Cambio, cx| e.cargar(PAUSA, cx))
            .detach();
        self.campo = Some(c);
        self
    }

    /// Si hay una sola, ya viene elegida: es para cuando lo que se quiere se dijo antes de abrir esto.
    pub fn con_una_alcanza(self, si: bool) -> Self {
        Self { con_una: si, ..self }
    }

    /// Quién recibe el teclado.
    pub fn foco(&self, cx: &gpui::App) -> FocusHandle {
        self.campo.as_ref().map_or(self.foco.clone(), |c| c.read(cx).foco.clone())
    }

    pub fn elegida(&self) -> Option<&Opcion> {
        self.opciones.get(self.elegida?)
    }

    fn cargar(&mut self, espera: Duration, cx: &mut Context<Self>) {
        let texto = self.campo.as_ref().map_or(String::new(), |c| c.read(cx).texto().trim().to_string());
        let (s, traer, reloj) = (self.serv.clone(), self.traer.clone(), cx.background_executor().clone());
        // Lo elegido era de la lista anterior: aceptar mientras se busca otra cosa mandaría lo que ya no se ve.
        self.elegida = None;
        let t = cx.background_executor().spawn(async move {
            reloj.timer(espera).await;
            traer(&s, &texto)
        });
        // Guardar la tarea nueva corta la anterior.
        self.carga = Some(cx.spawn(async move |this, cx| {
            let r = t.await;
            this.update(cx, |e, cx| {
                e.carga = None;
                (e.opciones, e.error) = match r {
                    Ok(v) => (Rc::new(v), String::new()),
                    Err(x) => (Rc::default(), format!("{x:#}")),
                };
                e.rollo.scroll_to_item(0);
                if e.con_una && e.opciones.len() == 1 {
                    e.elegir(0, cx);
                }
                cx.notify();
            })
            .ok();
        }));
        cx.emit(Cambio);
        cx.notify();
    }

    fn elegir(&mut self, i: usize, cx: &mut Context<Self>) {
        if self.carga.is_none() && i < self.opciones.len() {
            self.elegida = Some(i);
            self.rollo.scroll_to_item(i);
            cx.emit(Cambio);
            cx.notify();
        }
    }

    fn tecla(&mut self, e: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        match e.keystroke.key.as_str() {
            "down" => self.elegir(self.elegida.map_or(0, |i| i + 1), cx),
            "up" => self.elegir(self.elegida.map_or(0, |i| i.saturating_sub(1)), cx),
            _ => return,
        }
        cx.stop_propagation();
    }
}

impl Render for Eleccion {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let buscador = self
            .campo
            .as_ref()
            .map(|c| div().flex().flex_none().child(caja(c, false, window, cx)));
        let t = cx.global::<Tema>();
        let buscando = self.carga.is_some();
        let filas = self.opciones.iter().enumerate().map(|(i, o)| {
            let (elegida, encima) = (self.elegida == Some(i), t.encima);
            div()
                .id(i)
                .flex()
                .flex_none()
                .items_center()
                .gap_2()
                .min_h(med(34.))
                .px_2()
                .rounded_md()
                .cursor_pointer()
                .map(|d| if elegida { d.bg(t.elegido) } else { d.hover(move |d| d.bg(encima)) })
                .child(div().w(med(14.)).flex_none().children(elegida.then(|| icono("tilde", t.texto))))
                .children(o.color.map(|c| div().size(med(8.)).flex_none().rounded_full().bg(c)))
                .child(div().min_w_0().truncate().child(o.texto.clone()))
                .child(div().flex_1())
                .child(div().flex_none().text_size(med(12.)).text_color(t.apagado).child(o.detalle.clone()))
                .on_click(cx.listener(move |e, _, _, cx| e.elegir(i, cx)))
        });
        let texto: Option<SharedString> = match (buscando, self.opciones.is_empty()) {
            (true, true) => Some(tr!("Consultando Jira…").into()),
            (false, true) if self.error.is_empty() => Some(self.vacio.clone()),
            _ => None,
        };
        let falla = (!self.error.is_empty() && !buscando).then(|| {
            falla(self.error.clone(), t).child(
                div()
                    .id("reintentar")
                    .flex_none()
                    .text_color(t.texto)
                    .underline()
                    .cursor_pointer()
                    .child(tr!("Reintentar"))
                    .on_click(cx.listener(|e, _, _, cx| e.cargar(Duration::ZERO, cx))),
            )
        });
        let borde = if self.foco.is_focused(window) { t.acento } else { t.linea };
        div()
            .flex()
            .flex_col()
            .gap_2()
            .on_key_down(cx.listener(Self::tecla))
            .children(buscador)
            .child(
                div()
                    .id("opciones")
                    .track_focus(&self.foco)
                    .h(med(if self.con_una { ALTO_CORTO } else { ALTO }))
                    .flex()
                    .flex_col()
                    .overflow_y_scroll()
                    .track_scroll(&self.rollo)
                    .p_1()
                    .rounded_md()
                    .border_1()
                    .border_color(borde)
                    // Lo de la búsqueda anterior se sigue viendo, apagado, hasta que llega lo nuevo.
                    .when(buscando, |d| d.text_color(t.apagado))
                    .children(filas)
                    .children(texto.map(|x| div().px_3().py_2().text_color(t.apagado).child(x)))
                    .children(falla),
            )
    }
}
