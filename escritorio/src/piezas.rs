//! La plantilla de la ventana: medidas y piezas comunes. Toda pantalla se arma con esto, así un mismo control mide y se ve
//! igual en todos lados. Reglas:
//! - Cambiar de pestaña o de opción no agrega, saca ni corre nada: lo que no corresponde se apaga en su lugar.
//! - Cada pantalla tiene un solo botón principal, con texto y ancho fijos.
use gpui::{
    AnyElement, App, Div, ElementId, Entity, FocusHandle, FontWeight, Hsla, InteractiveElement, IntoElement, ParentElement, SharedString,
    Stateful, StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder,
};

use crate::{
    campo::Campo,
    medida::med,
    tema::{Tema, tinta_sobre},
    ventana::{acercar, icono},
};

const CONTROL: f32 = 32.;
const RENGLON: f32 = 38.;
const ROTULO: f32 = 120.;
const FILA: f32 = 46.;
const LETRA_CHICA: f32 = 12.;

/// La acción de la pantalla.
pub fn principal(id: &'static str, texto: &'static str, ocupado: bool, t: &Tema) -> Stateful<Div> {
    let tinta = tinta_sobre(t.acento);
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .w(med(140.))
        .h(med(36.))
        .rounded_md()
        .bg(t.acento)
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(tinta)
        .cursor_pointer()
        .hover(|d| d.opacity(0.9))
        .when(ocupado, |d| d.opacity(0.6))
        .child(texto)
}

pub fn secundario(id: &'static str, texto: &'static str, t: &Tema) -> Stateful<Div> {
    let encima = t.encima;
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .w(med(100.))
        .h(med(36.))
        .rounded_md()
        .border_1()
        .border_color(t.linea)
        .cursor_pointer()
        .hover(move |d| d.bg(encima))
        .child(texto)
}

/// Pocas opciones excluyentes, todas a la vista y del mismo ancho. El número, si hay, va aparte para que no corra el texto.
pub fn segmento(id: &'static str, texto: &'static str, cuenta: usize, activo: bool, t: &Tema) -> Stateful<Div> {
    let tinta = t.texto;
    div()
        .id(id)
        .flex_1()
        .h_full()
        .flex()
        .items_center()
        .justify_center()
        .gap_1()
        .rounded_md()
        .text_size(med(LETRA_CHICA))
        .cursor_pointer()
        .map(|d| {
            if activo {
                d.bg(t.elegido).text_color(t.texto)
            } else {
                d.text_color(t.apagado).hover(move |d| d.text_color(tinta))
            }
        })
        .child(texto)
        .when(cuenta > 0, |d| d.child(div().text_color(t.apagado).child(cuenta.to_string())))
}

/// Cuadradito con la inicial y el color de una cuenta. Cuadrado a propósito: los redondos son estados.
pub fn insignia(texto: &str, c: Hsla, t: &Tema) -> Div {
    cuadrado(texto.chars().next().unwrap_or('?').to_uppercase().to_string(), c, t)
}

fn cuadrado(texto: String, c: Hsla, t: &Tema) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(med(18.))
        .rounded(med(5.))
        .bg(c.opacity(0.25))
        .text_size(med(11.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(acercar(c, t))
        .child(texto)
}

/// Alguien, por sus iniciales. El color dice en qué estado está lo suyo, no quién es.
pub fn persona(nombre: &str, c: Hsla, t: &Tema) -> Div {
    let nombre = nombre.rsplit('/').next().unwrap_or(nombre);
    let mut palabras = nombre.split(|c: char| !c.is_alphanumeric()).filter(|p| !p.is_empty());
    let iniciales: String = match (palabras.next(), palabras.next()) {
        (Some(a), Some(b)) => a.chars().take(1).chain(b.chars().take(1)).collect(),
        (Some(a), None) => a.chars().take(2).collect(),
        _ => "?".into(),
    };
    cuadrado(iniciales.to_uppercase(), c, t).size(med(24.)).text_size(med(10.))
}

/// Una casilla: varias cosas de una lista que se eligen por separado.
pub fn tilde(si: bool, t: &Tema) -> Div {
    let tinta = tinta_sobre(t.acento);
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(med(16.))
        .rounded(med(4.))
        .border_1()
        .border_color(if si { t.acento } else { t.tenue })
        .when(si, |d| d.bg(t.acento).child(icono("tilde", tinta).size(med(11.))))
}

/// Un estado en una palabra, con su color.
pub fn estado(texto: impl Into<SharedString>, c: Hsla, t: &Tema) -> Div {
    div()
        .flex_none()
        .px(med(6.))
        .py(med(1.))
        .rounded(med(5.))
        .bg(c.opacity(0.18))
        .text_size(med(LETRA_CHICA))
        .text_color(acercar(c, t))
        .child(texto.into())
}

/// Algo no se pudo traer. Va arriba de lo que ya había, que se sigue viendo.
pub fn punto(c: Hsla) -> Div {
    div().size(med(7.)).flex_none().rounded_full().bg(c)
}

pub fn icono_aviso(t: &Tema) -> gpui::Svg {
    icono("alerta", t.aviso).flex_none().mt(med(2.))
}

pub fn falla(texto: String, t: &Tema) -> Div {
    div()
        .flex()
        .flex_none()
        .items_start()
        .gap_2()
        .px_5()
        .py_3()
        .text_color(acercar(t.mal, t))
        .child(icono("alerta", t.mal).size(med(15.)).mt(med(2.)))
        .child(div().flex_1().min_w_0().child(texto))
}

/// Abre un menú con más opciones. El rótulo dice qué se elige y el valor, lo elegido: se lee sin abrirlo.
pub fn desplegable(id: &'static str, rotulo: &'static str, valor: impl Into<SharedString>, t: &Tema) -> Stateful<Div> {
    let (encima, valor) = (t.encima, valor.into());
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .gap_2()
        .h(med(CONTROL))
        .max_w(med(260.))
        .px_3()
        .rounded_md()
        .border_1()
        .border_color(t.linea)
        .cursor_pointer()
        .hover(move |d| d.bg(encima))
        .when(!rotulo.is_empty(), |d| {
            d.child(div().flex_none().text_color(t.apagado).child(rotulo))
        })
        .child(div().min_w_0().truncate().child(valor))
        .child(icono("abajo", t.apagado))
}

/// Un dato con su icono, en letra chica.
pub fn dato(ic: &'static str, texto: impl Into<SharedString>, t: &Tema) -> Div {
    div()
        .flex()
        .items_center()
        .gap_1()
        .text_size(med(LETRA_CHICA))
        .text_color(t.apagado)
        .child(icono(ic, t.apagado))
        .child(div().min_w_0().truncate().child(texto.into()))
}

/// Qué tan cerca del tope está un porcentaje.
pub fn nivel(pct: f32, t: &Tema) -> Hsla {
    match pct {
        p if p >= 90. => t.mal,
        p if p >= 70. => t.aviso,
        _ => t.bien,
    }
}

pub fn barra(pct: f32, c: Hsla, t: &Tema) -> Div {
    let lleno = div().h_full().rounded_full().bg(c).w(gpui::relative((pct / 100.).clamp(0., 1.)));
    div().h(med(6.)).rounded_full().bg(t.linea).child(lleno)
}

/// La activa se marca con color y subrayado. No con negrita: ensancha la palabra y corre a las demás.
pub fn pestana(texto: &'static str, activa: bool, t: &Tema) -> Stateful<Div> {
    let tinta = t.texto;
    div()
        .id(texto)
        .h_full()
        .flex()
        .items_center()
        .border_b_2()
        .border_color(if activa { t.acento } else { gpui::transparent_black() })
        .text_color(if activa { t.texto } else { t.apagado })
        .cursor_pointer()
        .hover(move |d| d.text_color(tinta))
        .child(texto)
}

/// El renglón de contexto que va entre las pestañas y la lista.
pub fn contexto(t: &Tema) -> Div {
    div().flex().flex_none().items_center().h(med(RENGLON)).px_5().text_color(t.apagado)
}

pub fn accion(id: impl Into<ElementId>, ic: &'static str, c: Hsla, t: &Tema) -> Stateful<Div> {
    accion_sobre(id, ic, c, t.encima)
}

/// Un botón que queda encima del texto, con su propio fondo.
pub fn accion_flotante(id: impl Into<ElementId>, ic: &'static str, c: Hsla, t: &Tema) -> Stateful<Div> {
    accion_sobre(id, ic, c, t.encima_de(t.flota)).bg(t.flota)
}

fn accion_sobre(id: impl Into<ElementId>, ic: &'static str, c: Hsla, encima: Hsla) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(med(28.))
        .rounded_md()
        .cursor_pointer()
        .hover(move |d| d.bg(encima))
        .child(icono(ic, c).size(med(15.)))
}

/// Una fila de cualquier lista: icono, título y, si hace falta, un detalle abajo. Lo de la derecha se agrega después.
pub fn fila(id: impl Into<ElementId>, ic: &'static str, titulo: String, detalle: String, elegida: bool, t: &Tema) -> Stateful<Div> {
    fila_con(id, icono(ic, t.apagado).size(med(15.)), titulo, detalle, elegida, t)
}

/// Una fila cuyo comienzo no es un icono: la insignia de una cuenta, por ejemplo.
pub fn fila_con(
    id: impl Into<ElementId>,
    marca: impl IntoElement,
    titulo: String,
    detalle: String,
    elegida: bool,
    t: &Tema,
) -> Stateful<Div> {
    let (encima, elegido) = (t.encima, t.elegido);
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .gap_3()
        .h(med(FILA))
        .px_3()
        .rounded_md()
        .cursor_pointer()
        .map(|d| if elegida { d.bg(elegido) } else { d.hover(move |d| d.bg(encima)) })
        .child(marca)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(div().truncate().child(titulo))
                .when(!detalle.is_empty(), |d| {
                    d.child(div().truncate().text_size(med(LETRA_CHICA)).text_color(t.apagado).child(detalle))
                }),
        )
}

pub fn vacia(texto: &'static str, t: &Tema) -> AnyElement {
    div().p_3().text_color(t.apagado).child(texto).into_any_element()
}

/// Una pantalla sin nada para mostrar: qué pasa y qué se puede hacer.
pub fn sin_nada(titulo: &'static str, detalle: impl Into<SharedString>, t: &Tema) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .px_5()
        .py_4()
        .child(div().child(titulo))
        .child(div().text_size(med(LETRA_CHICA)).text_color(t.apagado).child(detalle.into()))
}

pub fn grupo(t: &Tema) -> Div {
    div().flex().flex_col().flex_none().py_2().border_t_1().border_color(t.linea)
}

/// Rótulo a la izquierda y control a la derecha.
pub fn renglon(rotulo: &'static str, control: impl IntoElement, activo: bool, t: &Tema) -> Div {
    let d = div()
        .flex()
        .flex_none()
        .items_center()
        .h(med(RENGLON))
        .child(div().w(med(ROTULO)).flex_none().text_color(t.apagado).child(rotulo))
        .child(div().flex().flex_1().min_w_0().items_center().gap_2().child(control));
    apagable(d, activo)
}

/// Lo que ahora no corresponde se queda en su lugar, tenue y sin responder al mouse.
pub fn apagable(d: Div, activo: bool) -> Div {
    d.relative().when(!activo, |d| {
        d.opacity(0.4).child(div().absolute().inset_0().occlude().cursor_not_allowed())
    })
}

pub fn caja(c: &Entity<Campo>, mal: bool, window: &Window, cx: &App) -> Div {
    let t = cx.global::<Tema>();
    let borde = match (mal, c.read(cx).foco.is_focused(window)) {
        (true, _) => t.mal,
        (_, true) => t.acento,
        _ => t.linea,
    };
    div()
        .flex()
        .flex_1()
        .min_w_0()
        .items_center()
        .h(med(CONTROL))
        .px_2()
        .rounded_md()
        .border_1()
        .border_color(borde)
        .child(div().flex_1().min_w_0().child(c.clone()))
}

pub struct Llave {
    pub titulo: &'static str,
    pub detalle: SharedString,
    pub si: bool,
    pub activa: bool,
    pub color: Hsla,
}

/// Prender o apagar algo. `al_cambiar` no se llama si está inactiva.
pub fn llave(
    l: Llave,
    foco: &FocusHandle,
    window: &Window,
    t: &Tema,
    al_cambiar: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> Div {
    let borde = if foco.is_focused(window) {
        t.acento
    } else {
        gpui::transparent_black()
    };
    let perilla = div()
        .w(med(32.))
        .h(med(18.))
        .p(med(2.))
        .flex()
        .rounded_full()
        .bg(if l.si { l.color } else { t.tenue })
        .when(l.si, |d| d.justify_end())
        .child(
            div()
                .size(med(14.))
                .rounded_full()
                .bg(if l.si { tinta_sobre(l.color) } else { t.flota }),
        );
    let d = div()
        .id(l.titulo)
        .track_focus(foco)
        .flex()
        .items_center()
        .gap_3()
        .py(med(6.))
        .min_h(med(FILA))
        .cursor_pointer()
        .child(div().flex_1().min_w_0().child(l.titulo).when(!l.detalle.is_empty(), |d| {
            d.child(div().text_size(med(LETRA_CHICA)).text_color(t.apagado).child(l.detalle))
        }))
        .child(
            div()
                .flex_none()
                .p(med(1.))
                .rounded_full()
                .border_1()
                .border_color(borde)
                .child(perilla),
        )
        .when(l.activa, |d| d.on_click(al_cambiar));
    apagable(div().flex_none().child(d), l.activa)
}

/// Un botón que acompaña a un dato o a un ajuste: chico, para no competir con la acción de la pantalla.
pub fn chico(id: impl Into<ElementId>, texto: impl Into<SharedString>, t: &Tema) -> Stateful<Div> {
    let encima = t.encima;
    div()
        .id(id)
        .flex_none()
        .px_3()
        .py_1()
        .rounded_md()
        .border_1()
        .border_color(t.linea_flota)
        .text_color(t.texto)
        .cursor_pointer()
        .hover(move |d| d.bg(encima))
        .child(texto.into())
}

/// Un ajuste: qué es y qué cambia a la izquierda, el control a la derecha.
pub fn ajuste(titulo: &'static str, detalle: impl Into<SharedString>, control: impl IntoElement, t: &Tema) -> Div {
    let detalle = detalle.into();
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap_5()
        .min_h(med(FILA))
        .py(med(6.))
        .child(div().flex_1().min_w_0().child(titulo).when(!detalle.is_empty(), |d| {
            d.child(div().text_size(med(LETRA_CHICA)).text_color(t.apagado).child(detalle))
        }))
        .child(div().flex_none().child(control))
}

/// Separa un grupo de ajustes del anterior.
pub fn subtitulo(texto: &'static str) -> Div {
    div().flex_none().pt_6().pb_1().font_weight(FontWeight::SEMIBOLD).child(texto)
}

/// El pie de un panel: a la izquierda la ayuda o el error, a la derecha el botón principal.
pub fn pie(ayuda: &'static str, error: Option<SharedString>, color_error: Hsla, boton: impl IntoElement, t: &Tema) -> Div {
    let texto = div().flex_1().min_w_0().text_size(med(LETRA_CHICA));
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap_3()
        .min_h(med(56.))
        .px_5()
        .border_t_1()
        .border_color(t.linea)
        .child(match error {
            Some(e) => texto.text_color(color_error).child(e),
            None => texto.truncate().text_color(t.apagado).child(ayuda),
        })
        .child(boton)
}
