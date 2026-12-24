//! Cómo se muestra una sesión: con quiénes se agrupa, su icono, su color y su texto. Y las piezas chicas de la lista.
use gpui::{Div, Hsla, InteractiveElement, ParentElement, SharedString, Stateful, Styled, Svg, div, prelude::FluentBuilder, svg};

use crate::{
    api::Sesion,
    medida::med,
    remoto, sistema,
    tema::{Tema, color},
};

/// Junta las sesiones por repo: un worktree cae con su repo aunque viva en otra carpeta. Cada grupo queda donde aparece su
/// primera sesión, así se respeta el orden manual. Una carpeta sin git es un grupo de una.
pub(super) fn por_repo<'a>(suyas: &[&'a Sesion]) -> Vec<(String, Vec<&'a Sesion>)> {
    let mut grupos: Vec<(String, Vec<&Sesion>)> = vec![];
    for s in suyas {
        let raiz = s.git.as_ref().map(|g| g.root.clone()).unwrap_or_default();
        match grupos.iter_mut().find(|(r, _)| !raiz.is_empty() && *r == raiz) {
            Some((_, items)) => items.push(s),
            None => grupos.push((raiz, vec![s])),
        }
    }
    grupos
}

pub fn corta(ruta: &str) -> String {
    let casa = remoto::otra().map_or_else(
        || sistema::casa().map(|c| c.to_string_lossy().into_owned()),
        |o| Some(o.casa.clone()),
    );
    let ruta = sistema::con_barras(ruta);
    let casa = casa.map(|c| sistema::con_barras(&c)).filter(|c| !c.is_empty());
    match casa.and_then(|c| ruta.strip_prefix(&c)) {
        Some(resto) if resto.is_empty() || resto.starts_with('/') => format!("~{resto}"),
        _ => ruta,
    }
}

pub(super) fn fila(id: String, alto: gpui::Rems, sangria: gpui::Rems, elegida: bool, t: &Tema) -> Stateful<Div> {
    let (encima, elegido) = (t.encima, t.elegido);
    div()
        .id(SharedString::from(id))
        .flex()
        .flex_none()
        .items_center()
        .gap_2()
        .h(alto)
        .mx(med(6.))
        .pl(sangria)
        .pr_2()
        .rounded_md()
        .cursor_pointer()
        .map(|d| if elegida { d.bg(elegido) } else { d.hover(move |d| d.bg(encima)) })
}

pub(super) fn nombre(texto: &str) -> Div {
    div().flex_1().min_w_0().truncate().child(texto.to_string())
}

pub fn icono(n: &str, c: Hsla) -> Svg {
    svg().path(format!("iconos/{n}.svg")).size(med(13.)).flex_none().text_color(c)
}

/// El color de una cuenta, acercado al del texto: tal cual se eligió no se lee en letra chica sobre todos los fondos.
pub fn legible(c: &str, t: &Tema) -> Hsla {
    acercar(color(c, t.apagado), t)
}

pub fn acercar(c: Hsla, t: &Tema) -> Hsla {
    c.blend(t.texto.opacity(0.4))
}

/// Qué es una sesión (la forma) y cómo está (el color), en un solo icono.
pub(super) fn marca(s: &Sesion, t: &Tema) -> Svg {
    icono(forma(s), tinta_estado(s, t).unwrap_or(t.apagado)).size(med(15.))
}

pub(super) fn forma(s: &Sesion) -> &'static str {
    match (s.kind.as_str(), &s.orchestrator) {
        ("shell", _) => "terminal",
        (_, Some(_)) => "orquesta",
        _ => "claude",
    }
}

/// None: no hay nada que avisar.
pub(super) fn tinta_estado(s: &Sesion, t: &Tema) -> Option<Hsla> {
    match s.state.as_str() {
        "working" => Some(t.aviso),
        "done" => Some(t.bien),
        "attention" | "error" => Some(t.mal),
        _ => None,
    }
}

pub fn texto_estado(s: &Sesion) -> &'static str {
    match (s.state.as_str(), s.wait.as_str()) {
        ("attention", "input") => tr!("te pregunta"),
        ("attention", "permission") => tr!("pide permiso"),
        ("attention", _) => tr!("te espera"),
        ("working", _) => tr!("trabajando"),
        ("done", _) => tr!("terminó"),
        ("ended", _) => tr!("cerrada"),
        ("error", _) => tr!("con error"),
        _ => "",
    }
}
