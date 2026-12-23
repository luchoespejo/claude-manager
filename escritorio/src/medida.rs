//! Las medidas de la interfaz, que siguen al zoom. Se escriben como a 100 %; lo que se pinta a mano o llega del mouse ya viene en
//! píxeles y se pasa por `zoom`. La letra de la terminal va aparte: tiene su propio tamaño.
use gpui::{Pixels, Rems, Size, Window, px, rems, size};

const BASE: f32 = 16.; // lo que mide un rem a 100 %

pub fn med(n: f32) -> Rems {
    rems(n / BASE)
}

/// 1 es el 100 %.
pub fn zoom(window: &Window) -> f32 {
    f32::from(window.rem_size()) / BASE
}

pub fn poner_zoom(cuanto: f32, window: &mut Window) {
    window.set_rem_size(px(BASE * cuanto));
}

/// Cuánto entra en la ventana, en las mismas medidas que el resto: con más zoom, entra menos.
pub fn ventana(window: &Window) -> Size<f32> {
    let (v, z) = (window.viewport_size(), zoom(window));
    size(f32::from(v.width) / z, f32::from(v.height) / z)
}

/// Una distancia en la pantalla, como la del mouse, en esas medidas.
pub fn a_medida(p: Pixels, window: &Window) -> f32 {
    f32::from(p) / zoom(window)
}
