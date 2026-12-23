//! Deslizador de pocas paradas, para valores que van de menos a más. Con el mouse se arrastra o se toca una parada; con el
//! teclado, izquierda y derecha.
use gpui::{
    Context, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent, MouseButton, MouseMoveEvent, ParentElement, Render, SharedString,
    Styled, Window, div, prelude::FluentBuilder,
};

use crate::{medida::med, tema::Tema};

pub struct Parada {
    pub valor: String,
    pub texto: SharedString,
}

pub struct Deslizador {
    pub foco: FocusHandle,
    paradas: Vec<Parada>,
    elegida: usize,
    arrastra: bool,
}

impl Deslizador {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            foco: cx.focus_handle(),
            paradas: vec![],
            elegida: 0,
            arrastra: false,
        }
    }

    pub fn valor(&self) -> &str {
        self.paradas.get(self.elegida).map_or("", |p| &p.valor)
    }

    /// Cambia las paradas y conserva la elegida si sigue estando.
    pub fn reemplazar(&mut self, paradas: Vec<Parada>, cx: &mut Context<Self>) {
        let antes = self.valor().to_string();
        self.poner(paradas, &antes, cx);
    }

    /// Cambia las paradas y cuál está elegida: cuando el valor lo decide otro.
    pub fn poner(&mut self, paradas: Vec<Parada>, valor: &str, cx: &mut Context<Self>) {
        self.elegida = paradas.iter().position(|p| p.valor == valor).unwrap_or(0);
        self.paradas = paradas;
        cx.notify();
    }

    pub fn correr(&mut self, adelante: bool, cx: &mut Context<Self>) {
        let ultima = self.paradas.len().saturating_sub(1);
        let i = if adelante {
            (self.elegida + 1).min(ultima)
        } else {
            self.elegida.saturating_sub(1)
        };
        self.mover(i, cx);
    }

    fn mover(&mut self, i: usize, cx: &mut Context<Self>) {
        if self.elegida != i {
            self.elegida = i;
            cx.notify();
        }
    }

    fn tecla(&mut self, e: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let ultima = self.paradas.len().saturating_sub(1);
        let i = match e.keystroke.key.as_str() {
            k @ ("left" | "right") => {
                self.correr(k == "right", cx);
                return cx.stop_propagation();
            }
            "home" => 0,
            "end" => ultima,
            _ => return,
        };
        self.mover(i, cx);
        cx.stop_propagation();
    }
}

impl Render for Deslizador {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.global::<Tema>();
        let (con_foco, ultima, elegida) = (self.foco.is_focused(window), self.paradas.len().saturating_sub(1), self.elegida);
        // Cada parada ocupa una celda igual y dibuja su mitad de riel a cada lado: así no hace falta medir nada en pantalla.
        let celdas = self.paradas.iter().enumerate().map(|(i, p)| {
            let tramo = |existe: bool, lleno: bool| {
                div()
                    .flex_1()
                    .h(med(4.))
                    .when(existe, |d| d.bg(if lleno { t.acento } else { t.linea }))
            };
            let marca = if i == elegida {
                div()
                    .size(med(16.))
                    .rounded_full()
                    .bg(t.acento)
                    .border_2()
                    .border_color(if con_foco { t.texto } else { t.flota })
            } else {
                div().size(med(8.)).rounded_full().bg(if i < elegida { t.acento } else { t.tenue })
            };
            div()
                .id(i)
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .items_center()
                .gap_1()
                .cursor_pointer()
                .child(
                    div()
                        .relative()
                        .w_full()
                        .h(med(20.))
                        .flex()
                        .items_center()
                        .child(tramo(i > 0, i <= elegida))
                        .child(tramo(i < ultima, i < elegida))
                        .child(div().absolute().inset_0().flex().items_center().justify_center().child(marca)),
                )
                .child(
                    div()
                        .text_size(med(12.))
                        .text_color(if i == elegida { t.texto } else { t.apagado })
                        .child(p.texto.clone()),
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |d, _, window, cx| {
                        window.prevent_default(); // no le saca el foco a lo que se estaba escribiendo
                        d.arrastra = true;
                        d.mover(i, cx);
                    }),
                )
                .on_mouse_move(cx.listener(move |d, e: &MouseMoveEvent, _, cx| {
                    d.arrastra &= e.pressed_button == Some(MouseButton::Left);
                    if d.arrastra {
                        d.mover(i, cx);
                    }
                }))
        });
        div()
            .id("deslizador")
            .track_focus(&self.foco)
            .on_key_down(cx.listener(Self::tecla))
            .flex()
            .w_full()
            .children(celdas)
    }
}
