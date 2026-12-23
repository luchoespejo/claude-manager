//! Texto para leer y para escribir, común a toda la ventana: Markdown, selección con el mouse y la caja de varios renglones.
pub mod editor;
pub mod markdown;
mod pluma;
mod seleccion;
pub mod texto;

pub use pluma::{Pluma, letra_chica};
pub use seleccion::{Leible, Seleccion, oido};

/// Un bloque: su dueño (un mensaje, un archivo) y su lugar adentro.
pub type Cual = (u64, u32);

/// Qué cambió entre dos listas: el tramo viejo que se va y cuántas entran en su lugar.
pub fn diferencia<T: PartialEq>(vieja: &[T], nueva: &[T]) -> (std::ops::Range<usize>, usize) {
    let a = vieja.iter().zip(nueva).take_while(|(x, y)| x == y).count();
    let b = vieja[a..]
        .iter()
        .rev()
        .zip(nueva[a..].iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    (a..vieja.len() - b, nueva.len() - a - b)
}
