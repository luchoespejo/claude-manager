//! Seleccionar texto que cruza varios bloques, y saber en qué se hizo clic. Quien muestra el texto pone la lista y qué hacer con cada
//! clic; el resto es igual en el chat y en el visor.
use std::{ops::Range, rc::Rc};

use gpui::{
    Bounds, Context, Entity, IntoElement, ListState, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, Styled,
    Window, canvas, px,
};

use super::{
    Cual,
    markdown::Hoja,
    texto::{self, Clave, Lugar, Registro},
};
use crate::enlaces::Cosa;

#[derive(Default)]
pub struct Seleccion {
    pub(super) registro: Registro,
    sel: Option<(Lugar, Lugar)>, // de dónde salió y hasta dónde llegó
    arrastra: bool,
    pub(super) encima: Option<(Clave, Range<usize>)>, // el enlace bajo el mouse
}

impl Seleccion {
    /// Las dos puntas, en el orden del texto.
    pub fn marcado(&self) -> Option<(Lugar, Lugar)> {
        let (a, b) = self.sel?;
        Some(if a <= b { (a, b) } else { (b, a) })
    }

    pub fn hay(&self) -> bool {
        self.sel.is_some_and(|(a, b)| a != b)
    }

    pub fn limpiar(&mut self) {
        (self.sel, self.encima) = (None, None);
    }

    /// Si ese bloque tiene algo marcado: evita leer los que no.
    pub fn toca(&self, c: Cual) -> bool {
        self.marcado()
            .is_some_and(|(a, b)| c >= (a.hoja.0, a.hoja.1) && c <= (b.hoja.0, b.hoja.1))
    }

    /// Lo marcado, sacado de los datos y no de la pantalla: lo que quedó afuera al correrla también cuenta.
    pub fn copia(&self, bloques: &[(Cual, Vec<Rc<Hoja>>)], entre: &str) -> String {
        let Some(s) = self.marcado() else { return String::new() };
        let mut sale = String::new();
        let mut hubo = false;
        for (c, hojas) in bloques {
            for (i, h) in hojas.iter().enumerate() {
                let clave = (c.0, c.1, h.n);
                // Un renglón vacío no tiene nada marcado, pero su salto de línea sí cuenta.
                let vacia = h.texto.is_empty() && clave >= s.0.hoja && clave <= s.1.hoja;
                let r = texto::parte(h, clave, s);
                if r.is_none() && !vacia {
                    continue;
                }
                if hubo {
                    sale.push_str(if i == 0 { entre } else { &h.antes });
                }
                hubo = true;
                sale.push_str(&h.texto[r.unwrap_or(0..0)]);
            }
        }
        sale
    }

    pub fn todo(&mut self, bloques: &[(Cual, Vec<Rc<Hoja>>)]) {
        let en = |(c, h): (&Cual, &Rc<Hoja>), byte| Lugar {
            hoja: (c.0, c.1, h.n),
            byte,
        };
        let mut hojas = bloques.iter().flat_map(|(c, v)| v.iter().map(move |h| (c, h)));
        let Some(a) = hojas.next() else { return };
        let b = hojas.last().unwrap_or(a);
        self.sel = Some((en(a, 0), en(b, b.1.texto.len())));
    }

    pub fn apretar(&mut self, e: &MouseDownEvent) {
        let Some((l, _)) = texto::en(&self.registro, e.position) else {
            return;
        };
        let ancla = self.sel.filter(|_| e.modifiers.shift).map_or(l, |s| s.0);
        self.sel = match e.click_count {
            1 => Some((ancla, l)),
            n => {
                let r = self.registro.borrow();
                let h = r.iter().find(|d| d.clave == l.hoja).map(|d| d.hoja.clone());
                h.map(|h| {
                    let r = if n == 2 { palabra(&h.texto, l.byte) } else { 0..h.texto.len() };
                    let en = |byte| Lugar { byte, ..l };
                    (en(r.start), en(r.end))
                })
            }
        };
        self.arrastra = e.click_count == 1;
    }

    /// Devuelve cuánto hay que correr el texto y si hay que volver a dibujar.
    fn mover(&mut self, p: Point<Pixels>, apretado: bool, caja: Bounds<Pixels>) -> (Pixels, bool) {
        self.arrastra &= apretado; // se pudo soltar afuera de la ventana
        if !self.arrastra {
            let encima = texto::cosa_en(&self.registro, p).map(|(c, r, _)| (c, r));
            let cambio = encima != self.encima;
            self.encima = encima;
            return (px(0.), cambio);
        }
        // Más allá del borde el texto corre: tanto más rápido cuanto más lejos esté el mouse.
        let pasa = (p.y - caja.bottom()).max(px(0.)) - (caja.top() - p.y).max(px(0.));
        let mut cambio = pasa != px(0.);
        if let (Some((l, _)), Some(s)) = (texto::en(&self.registro, p), self.sel.as_mut()) {
            cambio |= s.1 != l;
            s.1 = l;
        }
        (pasa / 4., cambio)
    }

    /// Si fue un clic y no un arrastre.
    fn soltar(&mut self) -> bool {
        if !std::mem::take(&mut self.arrastra) || self.hay() {
            return false;
        }
        self.sel = None;
        true
    }

    pub fn cosa_en(&self, p: Point<Pixels>) -> Option<(Clave, Cosa)> {
        texto::cosa_en(&self.registro, p).map(|(c, _, x)| (c, x))
    }

    pub fn hoja_en(&self, p: Point<Pixels>) -> Option<Clave> {
        texto::en(&self.registro, p).map(|(l, _)| l.hoja)
    }
}

/// Quien muestra texto que se puede seleccionar.
pub trait Leible: Sized + 'static {
    fn seleccion(&mut self) -> &mut Seleccion;
    fn lista(&self) -> &ListState;
    fn correr(&mut self, cuanto: Pixels);
    /// Un clic, sin arrastrar, sobre algo que se puede abrir.
    fn abrir(&mut self, clave: Clave, cosa: Cosa, donde: Point<Pixels>, cx: &mut Context<Self>);

    fn mueve(&mut self, p: Point<Pixels>, apretado: bool, cx: &mut Context<Self>) {
        let caja = self.lista().viewport_bounds();
        let (cuanto, cambio) = self.seleccion().mover(p, apretado, caja);
        if cuanto != px(0.) {
            self.correr(cuanto);
        }
        if cambio {
            cx.notify();
        }
    }

    fn suelta(&mut self, e: &MouseUpEvent, cx: &mut Context<Self>) {
        if !self.seleccion().soltar() {
            return;
        }
        if let Some((clave, cosa)) = self.seleccion().cosa_en(e.position) {
            self.abrir(clave, cosa, e.position, cx);
        }
        cx.notify();
    }
}

/// Va antes que la lista: vacía lo anotado en el cuadro anterior. Y escucha el mouse en toda la ventana, porque una selección sigue
/// aunque el mouse se vaya del texto.
pub fn oido<T: Leible>(x: &mut T, este: Entity<T>, window: &mut Window, cx: &mut Context<T>) -> impl IntoElement + use<T> {
    // Con el mouse quieto afuera no llegan movimientos, pero el texto tiene que seguir corriendo.
    if x.seleccion().arrastra && !x.lista().viewport_bounds().contains(&window.mouse_position()) {
        cx.on_next_frame(window, |x, window, cx| {
            if x.seleccion().arrastra {
                x.mueve(window.mouse_position(), true, cx);
            }
        });
    }
    let registro = x.seleccion().registro.clone();
    canvas(
        |_, _, _| (),
        move |_, _, window, _| {
            registro.borrow_mut().clear();
            let (mueve, suelta) = (este.clone(), este.clone());
            window.on_mouse_event(move |e: &MouseMoveEvent, fase, _, cx| {
                if fase.bubble() {
                    mueve.update(cx, |c, cx| c.mueve(e.position, e.pressed_button == Some(MouseButton::Left), cx));
                }
            });
            window.on_mouse_event(move |e: &MouseUpEvent, fase, _, cx| {
                if fase.bubble() && e.button == MouseButton::Left {
                    suelta.update(cx, |c, cx| c.suelta(e, cx));
                }
            });
        },
    )
    .absolute()
    .size_full()
}

/// La palabra de ese lugar. Los guiones y las barras cuentan: así un doble clic toma entera una ruta o una opción de un comando.
fn palabra(t: &str, i: usize) -> Range<usize> {
    let es = |c: char| c.is_alphanumeric() || "_-./~".contains(c);
    let d = t[..i].trim_end_matches(es).len();
    let h = t.len() - t[i..].trim_start_matches(es).len();
    d..h
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doble_clic_toma_la_ruta_entera() {
        let t = "abrí src/año-1.rs, dale";
        assert_eq!(&t[palabra(t, 8)], "src/año-1.rs");
        assert_eq!(palabra("", 0), 0..0);
    }

    #[test]
    fn copia_los_renglones_vacios_del_medio() {
        let bloques: Vec<(Cual, Vec<Rc<Hoja>>)> = ["uno", "", "tres"]
            .iter()
            .enumerate()
            .map(|(i, t)| ((1, i as u32), vec![Hoja::llana(1, *t, "")]))
            .collect();
        let mut s = Seleccion::default();
        assert_eq!(s.copia(&bloques, "\n"), "");
        s.todo(&bloques);
        assert_eq!(s.copia(&bloques, "\n"), "uno\n\ntres");
    }
}
