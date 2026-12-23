//! Lo que se abre encima de la ventana y manda algo: un comentario, un cambio de estado, los datos de otra PC. Queda abierto hasta que
//! el servidor confirma: si lo rechaza, lo escrito sigue ahí con el motivo abajo.
mod formulario;
mod marcar;

use std::{cell::RefCell, rc::Rc};

use anyhow::Result;
use gpui::{AnyElement, Div, FontWeight, ParentElement, SharedString, Styled, div};
use serde_json::Value;

pub use self::{
    formulario::Formulario,
    marcar::{Marca, Marcar},
};
use crate::{api::Servidor, medida::med, tema::Tema, ventana::Ventana};

/// Lo que se le pide al servidor. Corre en un hilo de fondo.
pub type Trabajo = Box<dyn FnOnce(&Servidor) -> Result<Value> + Send>;
/// Lo que hace la ventana con la respuesta.
pub type Listo = Rc<dyn Fn(&mut Ventana, Value, &mut gpui::Window, &mut gpui::Context<Ventana>)>;
/// Muestra el rechazo adentro de lo que se abrió. Devuelve false si ya no está.
pub type AlFallar = Rc<dyn Fn(SharedString, &mut gpui::App) -> bool>;

/// Un trabajo se hace una sola vez, aunque el pedido a la ventana sea una función que se puede llamar varias.
pub struct Encargo(RefCell<Option<Trabajo>>);
impl Encargo {
    pub fn new(t: Trabajo) -> Self {
        Self(RefCell::new(Some(t)))
    }
    pub fn tomar(&self) -> Option<Trabajo> {
        self.0.borrow_mut().take()
    }
}

/// El marco común: título arriba, lo propio en el medio y el pie con los botones.
pub fn marco(titulo: SharedString, ancho: f32, cuerpo: AnyElement, pie: Div, t: &Tema) -> Div {
    div()
        .w(med(ancho))
        .max_h_full()
        .flex()
        .flex_col()
        .rounded_xl()
        .overflow_hidden()
        .bg(t.flota)
        .border_1()
        .border_color(t.linea_flota)
        .shadow_lg()
        .text_size(med(13.))
        .child(
            div()
                .flex_none()
                .px_5()
                .pt_4()
                .pb_2()
                .text_size(med(15.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(titulo),
        )
        .child(cuerpo)
        .child(pie)
}
