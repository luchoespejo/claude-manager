//! Lo que la ventana dice por su cuenta: el cartel de abajo a la derecha y los cartelitos que explican un icono.
use std::time::Duration;

use gpui::{
    AnyView, App, AppContext, Context, Div, InteractiveElement, IntoElement, ParentElement, Render, SharedString,
    StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder,
};

use super::Ventana;
use crate::{medida::med, menu::Accion, tema::Tema};

/// Un cartel abajo a la derecha: algo que salió mal o algo que se hizo, con lo que se puede hacer al respecto.
pub(super) struct Aviso {
    pub(super) texto: SharedString,
    pub(super) mal: bool,
    pub(super) accion: Option<(&'static str, Accion)>,
    pub(super) n: usize,
}

/// El cartelito que explica un botón que es solo un icono.
pub(super) struct Cartel {
    pub(super) texto: SharedString,
    pub(super) vez: usize,
}

/// Hay algo abierto encima: el cartelito del botón que lo abrió no tiene que quedar tapándolo.
pub(super) struct Tapada {
    pub(super) si: bool,
    pub(super) vez: usize, // sube cuando cambia lo que hay debajo del ratón: un cartelito de antes ya no va
    pub(super) quieto: Option<gpui::Point<gpui::Pixels>>, // dónde estaba el ratón entonces: el que estaba por salir nace ahí mismo
}
impl gpui::Global for Tapada {}

/// Lo que nombraban los cartelitos a la vista ya no está ahí.
pub fn olvidar_carteles(window: &Window, cx: &mut App) {
    let tapa = cx.global_mut::<Tapada>();
    tapa.vez += 1;
    tapa.quieto = Some(window.mouse_position());
}

impl Render for Cartel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tapa = cx.global::<Tapada>();
        let viejo = tapa.vez != self.vez || tapa.quieto == Some(window.mouse_position());
        let t = cx.global::<Tema>();
        div()
            .when(tapa.si || viejo, |d| d.invisible())
            .px_2()
            .py_1()
            .rounded_md()
            .bg(t.flota)
            .border_1()
            .border_color(t.linea_flota)
            .text_color(t.texto)
            .text_size(med(12.))
            .font_family(t.fuente_ui.clone())
            .child(self.texto.clone())
    }
}

pub fn cartel(texto: impl Into<SharedString>) -> impl Fn(&mut Window, &mut App) -> AnyView {
    let texto = texto.into();
    move |_, cx| {
        let vez = cx.global::<Tapada>().vez;
        cx.new(|_| Cartel { texto: texto.clone(), vez }).into()
    }
}

impl Ventana {
    /// Algo salió mal.
    pub fn avisar(&mut self, texto: String, cx: &mut Context<Self>) {
        self.mostrar_aviso(texto.into(), true, None, cx);
    }

    /// Algo se hizo.
    pub fn contar(&mut self, texto: &'static str, cx: &mut Context<Self>) {
        self.mostrar_aviso(texto.into(), false, None, cx);
    }

    pub fn decir(&mut self, texto: String, cx: &mut Context<Self>) {
        self.mostrar_aviso(texto.into(), false, None, cx);
    }

    pub(super) fn mostrar_aviso(&mut self, texto: SharedString, mal: bool, accion: Option<(&'static str, Accion)>, cx: &mut Context<Self>) {
        self.avisos += 1;
        let n = self.avisos;
        // Lo que contesta git o un hook puede ser largo: hay que llegar a leerlo.
        let segundos = if mal { (8 + texto.len() as u64 / 25).min(30) } else { 6 };
        self.aviso = Some(Aviso { texto, mal, accion, n });
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(segundos)).await;
            this.update(cx, |v, cx| {
                if v.aviso.as_ref().is_some_and(|a| a.n == n) {
                    v.aviso = None;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn dibujar_aviso(&self, cx: &mut Context<Self>) -> Option<Div> {
        let a = self.aviso.as_ref()?;
        let t = cx.global::<Tema>();
        let encima = t.encima;
        let boton = a.accion.clone().map(|(texto, hacer)| {
            div()
                .id("aviso-accion")
                .flex_none()
                .px_2()
                .py_1()
                .rounded_md()
                .text_color(t.acento)
                .cursor_pointer()
                .hover(move |d| d.bg(encima))
                .child(texto)
                .on_click(cx.listener(move |v, _, window, cx| {
                    v.aviso = None;
                    hacer(v, window, cx);
                    cx.notify();
                }))
        });
        Some(
            div()
                .occlude()
                .absolute()
                .bottom_4()
                .right_4()
                .max_w(med(420.))
                .flex()
                .items_start()
                .gap_2()
                .pl_3()
                .pr_1()
                .py_1()
                .rounded_md()
                .bg(t.flota)
                .border_1()
                .border_color(if a.mal { t.mal } else { t.linea_flota })
                .shadow_lg()
                .child(
                    div()
                        .id("aviso-texto")
                        .min_w_0()
                        .py(med(4.))
                        .max_h(med(260.))
                        .overflow_y_scroll()
                        .child(a.texto.clone()),
                )
                .children(boton)
                .child(
                    crate::piezas::accion("aviso-cerrar", "cerrar", t.apagado, t).on_click(cx.listener(|v, _, _, cx| {
                        v.aviso = None;
                        cx.notify();
                    })),
                ),
        )
    }
}
