//! Lo que se ve mientras se dicta. El micrófono es de la ventana; la caja del chat y la barra de la terminal dibujan esto.
use gpui::{Div, ParentElement, Styled, div};

use crate::{medida::med, tema::Tema};

pub const BARRAS: usize = 28;

#[derive(Clone, Debug, PartialEq)]
pub enum Voz {
    Grabando { niveles: Vec<f32>, segundos: usize, mudo: bool },
    Transcribiendo,
    Conversando(Turno),
}

/// En qué anda el modo conversación.
#[derive(Clone, Debug, PartialEq)]
pub enum Turno {
    Oyendo(Vec<f32>),
    Transcribiendo,
    PorMandar(u32), // segundos que faltan
    Esperando,      // a claude
}

impl Voz {
    /// Enter cierra lo que se dice. Mientras trabaja claude no hay nada que cerrar: manda lo que se haya escrito.
    pub fn toma_enter(&self) -> bool {
        *self != Self::Conversando(Turno::Esperando)
    }
}

/// La voz común anda por el 5 % del máximo: con una escala directa las barras no se moverían.
fn alto(nivel: f32) -> f32 {
    (3. + nivel.sqrt() * 34.).min(20.)
}

/// Las barras y el tiempo.
pub fn onda(niveles: &[f32], segundos: usize, t: &Tema) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap_3()
        .child(barras(niveles, t))
        .child(
            div()
                .flex_none()
                .w(med(36.))
                .child(format!("{}:{:02}", segundos / 60, segundos % 60)),
        )
}

/// Lo que falta para completar el ancho va quieto, así nada se corre al empezar.
pub fn barras(niveles: &[f32], t: &Tema) -> Div {
    let faltan = BARRAS.saturating_sub(niveles.len());
    let barras = std::iter::repeat_n(0., faltan).chain(niveles.iter().copied()).map(|n| {
        div()
            .w(med(3.))
            .h(med(alto(n)))
            .rounded_full()
            .bg(if n > 0.01 { t.acento } else { t.tenue })
    });
    div().flex().flex_none().items_center().gap(med(2.)).h(med(22.)).children(barras)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn las_barras_se_mueven_con_la_voz_y_no_se_salen() {
        assert_eq!(alto(0.), 3.);
        assert!(alto(0.05) > 9.);
        assert_eq!(alto(1.), 20.);
    }
}
