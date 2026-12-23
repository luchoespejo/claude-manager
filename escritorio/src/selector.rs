//! Selector: muestra la opción elegida y despliega las demás. Se usa con el mouse o con Tab, flechas y Enter.
use gpui::{
    Anchor, Context, EventEmitter, FocusHandle, Hsla, InteractiveElement, IntoElement, KeyDownEvent, MouseButton, ParentElement, Render,
    ScrollHandle, SharedString, StatefulInteractiveElement, Styled, Window, anchored, deferred, div, prelude::FluentBuilder, px,
};

use crate::{medida::med, tema::Tema, ventana::icono};

/// Se eligió una opción.
pub struct Elegido {
    pub con_mouse: bool,
}

pub struct Opcion {
    pub valor: String,
    pub texto: SharedString,
    pub color: Option<Hsla>,
    pub detalle: SharedString,
}

impl Opcion {
    pub fn new(valor: &str, texto: &str) -> Self {
        Self {
            valor: valor.into(),
            texto: texto.to_string().into(),
            color: None,
            detalle: SharedString::default(),
        }
    }

    pub fn color(self, c: Hsla) -> Self {
        Self { color: Some(c), ..self }
    }

    pub fn detalle(self, d: &str) -> Self {
        Self {
            detalle: d.to_string().into(),
            ..self
        }
    }
}

pub struct Selector {
    pub foco: FocusHandle,
    opciones: Vec<Opcion>,
    elegida: usize,
    marcada: Option<usize>, // Some = desplegado
    rollo: ScrollHandle,
}
impl EventEmitter<Elegido> for Selector {}

impl Selector {
    pub fn new(opciones: Vec<Opcion>, valor: &str, cx: &mut Context<Self>) -> Self {
        let elegida = opciones.iter().position(|o| o.valor == valor).unwrap_or(0);
        Self {
            foco: cx.focus_handle().tab_stop(true),
            opciones,
            elegida,
            marcada: None,
            rollo: ScrollHandle::new(),
        }
    }

    pub fn valor(&self) -> &str {
        self.opciones.get(self.elegida).map_or("", |o| &o.valor)
    }

    pub fn cuantas(&self) -> usize {
        self.opciones.len()
    }

    /// Cambia la elegida sin avisar: lo hizo el formulario, no la persona.
    pub fn poner(&mut self, valor: &str, cx: &mut Context<Self>) {
        if let Some(i) = self.opciones.iter().position(|o| o.valor == valor) {
            self.elegida = i;
            cx.notify();
        }
    }

    /// Cambia la lista y conserva lo elegido si sigue estando; si no, vuelve a la primera.
    pub fn reemplazar(&mut self, opciones: Vec<Opcion>, cx: &mut Context<Self>) {
        let antes = self.valor().to_string();
        self.opciones = opciones;
        self.elegida = self.opciones.iter().position(|o| o.valor == antes).unwrap_or(0);
        self.marcada = None;
        cx.notify();
    }

    fn elegir(&mut self, i: usize, con_mouse: bool, cx: &mut Context<Self>) {
        self.elegida = i;
        self.marcada = None;
        cx.emit(Elegido { con_mouse });
        cx.notify();
    }

    fn tecla(&mut self, e: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let n = self.opciones.len();
        match (e.keystroke.key.as_str(), self.marcada) {
            ("escape", Some(_)) => self.marcada = None,
            ("enter" | "space", Some(i)) => self.elegir(i, false, cx),
            ("down", Some(i)) => self.marcada = Some((i + 1) % n),
            ("up", Some(i)) => self.marcada = Some((i + n - 1) % n),
            ("space" | "down" | "up", None) => self.marcada = Some(self.elegida),
            _ => return,
        }
        if let Some(i) = self.marcada {
            self.rollo.scroll_to_item(i);
        }
        cx.stop_propagation();
        cx.notify();
    }

    fn menu(&self, marcada: usize, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let t = cx.global::<Tema>();
        let (elegido, apagado) = (t.elegido, t.apagado);
        let filas = self.opciones.iter().enumerate().map(|(i, o)| {
            div()
                .id(i)
                .flex()
                .items_center()
                .gap_2()
                .min_h(med(32.))
                .flex_none()
                .py(med(5.))
                .px_2()
                .rounded_md()
                .cursor_pointer()
                .when(marcada == i, |d| d.bg(elegido))
                .child(div().w(med(14.)).children((i == self.elegida).then(|| icono("tilde", apagado))))
                .children(o.color.map(|c| div().size(med(8.)).rounded_full().bg(c)))
                .child(div().flex_1().child(o.texto.clone()).when(!o.detalle.is_empty(), |d| {
                    d.child(div().text_size(med(12.)).text_color(apagado).child(o.detalle.clone()))
                }))
                .on_hover(cx.listener(move |s, encima: &bool, _, cx| {
                    if *encima && s.marcada.is_some() {
                        s.marcada = Some(i);
                        cx.notify();
                    }
                }))
                .on_click(cx.listener(move |s, _, _, cx| s.elegir(i, true, cx)))
        });
        div()
            .id("menu")
            .occlude()
            .min_w(med(210.))
            .max_w(med(340.))
            .max_h(med(380.))
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .track_scroll(&self.rollo)
            .p_1()
            .mt_1()
            .rounded_lg()
            .bg(t.flota)
            .border_1()
            .border_color(t.linea_flota)
            .shadow_lg()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down_out(cx.listener(|s, _, _, cx| {
                s.marcada = None;
                cx.notify();
            }))
            .children(filas)
    }
}

impl Render for Selector {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let menu = self.marcada.map(|m| self.menu(m, cx));
        let t = cx.global::<Tema>();
        let encima = t.encima;
        let o = &self.opciones[self.elegida];
        div()
            .id("selector")
            .relative()
            .track_focus(&self.foco)
            .on_key_down(cx.listener(Self::tecla))
            .flex()
            .flex_none()
            .items_center()
            .gap(med(6.))
            .h(med(30.))
            .px_2()
            .rounded_md()
            .border_1()
            .border_color(if self.foco.is_focused(window) {
                t.acento
            } else {
                gpui::transparent_black()
            })
            .cursor_pointer()
            .hover(move |d| d.bg(encima))
            .when(menu.is_some(), |d| d.bg(encima))
            .children(o.color.map(|c| div().size(med(8.)).rounded_full().bg(c)))
            .child(o.texto.clone())
            .child(icono("abajo", t.apagado))
            // Desplegado no escucha clics: el que cierra el menú no tiene que volver a abrirlo.
            .when(menu.is_none(), |d| {
                d.on_click(cx.listener(|s, _, window, cx| {
                    s.marcada = Some(s.elegida);
                    window.focus(&s.foco, cx);
                    cx.notify();
                }))
            })
            .children(menu.map(|m| {
                let capa = anchored().anchor(Anchor::TopLeft).snap_to_window_with_margin(px(8.)).child(m);
                div().absolute().top_full().left_0().child(deferred(capa).priority(2))
            }))
    }
}
