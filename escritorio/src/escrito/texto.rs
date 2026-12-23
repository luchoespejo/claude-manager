//! El texto de la conversación: se dibuja, se selecciona con el mouse aunque cruce varios mensajes y sabe qué hay para abrir.
//! GPUI no trae texto seleccionable: acá cada hoja anota dónde quedó y el hilo resuelve el mouse contra esas anotaciones.
use std::{cell::RefCell, ops::Range, rc::Rc};

use gpui::{
    App, Bounds, CursorStyle, Element, ElementId, FontStyle, FontWeight, GlobalElementId, HighlightStyle, Hitbox, HitboxBehavior, Hsla,
    InspectorElementId, LayoutId, Pixels, Point, SharedString, StrikethroughStyle, StyledText, TextLayout, UnderlineStyle, Window, fill,
    point, px,
};

use super::markdown::{Estilo, Hoja};
use crate::{enlaces::Cosa, tema::Tema};

/// Qué hoja es: mensaje, bloque y lugar dentro del bloque. Como los tres crecen, ordenar claves es ordenar la conversación, y siguen
/// valiendo aunque se plieguen turnos o lleguen mensajes nuevos.
pub type Clave = (u64, u32, u32);

/// Un punto del texto: la hoja y el byte.
#[derive(Clone, Copy, PartialEq, PartialOrd, Debug)]
pub struct Lugar {
    pub hoja: Clave,
    pub byte: usize,
}

pub struct Dibujada {
    pub clave: Clave,
    pub hoja: Rc<Hoja>,
    plano: TextLayout,
    caja: Bounds<Pixels>, // lo que se ve de ella
}

/// Las hojas del último cuadro, de arriba a abajo.
pub type Registro = Rc<RefCell<Vec<Dibujada>>>;

/// El punto del texto más cercano al mouse, y si el mouse está justo encima.
pub fn en(registro: &Registro, p: Point<Pixels>) -> Option<(Lugar, bool)> {
    let r = registro.borrow();
    let lejos = |d: &Dibujada| {
        let eje = |a: Pixels, b: Pixels, x: Pixels| (a - x).max(x - b).max(px(0.));
        let (x, y) = (eje(d.caja.left(), d.caja.right(), p.x), eje(d.caja.top(), d.caja.bottom(), p.y));
        // Primero el renglón, después la columna: al arrastrar por el margen se sigue la altura del mouse.
        (f32::from(y) * 10_000. + f32::from(x)) as i64
    };
    let d = r.iter().min_by_key(|d| lejos(d))?;
    let encima = d.caja.contains(&p) && d.plano.index_for_position(p).is_ok();
    let lugar = Lugar {
        hoja: d.clave,
        byte: cerca(&d.plano, p),
    };
    Some((lugar, encima))
}

/// Lo que se puede abrir debajo del mouse, con la hoja donde está.
pub fn cosa_en(registro: &Registro, p: Point<Pixels>) -> Option<(Clave, Range<usize>, Cosa)> {
    let r = registro.borrow();
    let d = r.iter().find(|d| d.caja.contains(&p))?;
    let i = d.plano.index_for_position(p).ok()?;
    let (r, c) = d.hoja.cosas.iter().find(|(r, _)| r.contains(&i))?;
    Some((d.clave, r.clone(), c.clone()))
}

/// El borde de letra más cercano a un punto, aunque caiga afuera del texto.
pub fn cerca(plano: &TextLayout, p: Point<Pixels>) -> usize {
    let (caja, alto) = (plano.bounds(), plano.line_height());
    if p.y < caja.top() {
        return 0;
    }
    let (mut y, mut desde) = (caja.top(), 0);
    for l in plano.line_layouts() {
        let abajo = y + l.size(alto).height;
        if p.y < abajo {
            let (Ok(i) | Err(i)) = l.closest_index_for_position(point(p.x - caja.left(), p.y - y), alto);
            return (desde + i).min(plano.len());
        }
        (y, desde) = (abajo, desde + l.len() + 1);
    }
    plano.len()
}

/// Pinta el fondo de lo seleccionado, renglón por renglón. Los del medio van hasta el borde, como en cualquier editor.
pub fn pintar_seleccion(plano: &TextLayout, r: &Range<usize>, c: Hsla, window: &mut Window) {
    let (Some(a), Some(b)) = (plano.position_for_index(r.start), plano.position_for_index(r.end)) else {
        return;
    };
    let (caja, alto) = (plano.bounds(), plano.line_height());
    let renglon = |y, desde, hasta| Bounds::from_corners(point(desde, y), point(hasta, y + alto));
    if a.y == b.y {
        return window.paint_quad(fill(renglon(a.y, a.x, b.x), c));
    }
    window.paint_quad(fill(renglon(a.y, a.x, caja.right()), c));
    if b.y > a.y + alto {
        let medio = Bounds::from_corners(point(caja.left(), a.y + alto), point(caja.right(), b.y));
        window.paint_quad(fill(medio, c));
    }
    window.paint_quad(fill(renglon(b.y, caja.left(), b.x), c));
}

/// Marca la hoja que hace de título de una herramienta: ahí el clic despliega, así que su archivo no se muestra como enlace.
pub const ENCABEZADO: &str = "encabezado";

/// Una hoja en pantalla.
pub struct Letra {
    clave: Clave,
    hoja: Rc<Hoja>,
    texto: StyledText,
    sel: Option<Range<usize>>,
    color: Hsla,
    registro: Registro,
}

impl Letra {
    pub fn new(
        clave: Clave,
        hoja: Rc<Hoja>,
        sel: Option<(Lugar, Lugar)>,
        encima: Option<&Range<usize>>,
        registro: Registro,
        t: &Tema,
    ) -> Self {
        let sel = sel.and_then(|s| parte(&hoja, clave, s));
        let mono: Vec<(Range<usize>, SharedString)> = hoja
            .estilos
            .iter()
            .filter(|(_, e)| e.codigo)
            .map(|(r, _)| (r.clone(), t.fuente.family.clone()))
            .collect();
        let texto = StyledText::new(hoja.texto.clone())
            .with_highlights(tramos(&hoja, encima, t))
            .with_font_family_overrides(mono);
        Self {
            clave,
            hoja,
            texto,
            sel,
            color: t.acento.opacity(0.3),
            registro,
        }
    }
}

/// Qué parte de una hoja cae adentro de la selección.
pub fn parte(hoja: &Hoja, clave: Clave, (a, b): (Lugar, Lugar)) -> Option<Range<usize>> {
    if clave < a.hoja || clave > b.hoja {
        return None;
    }
    let largo = hoja.texto.len();
    // El texto pudo cambiar desde que se marcó (se plegó una salida larga): nunca pasarse ni partir una letra.
    let ajusta = |i: usize| (0..=i.min(largo)).rev().find(|i| hoja.texto.is_char_boundary(*i)).unwrap_or(0);
    let d = if clave == a.hoja { ajusta(a.byte) } else { 0 };
    let h = if clave == b.hoja { ajusta(b.byte) } else { largo };
    (d < h).then_some(d..h)
}

/// Junta formato, enlaces y lo que está bajo el mouse en tramos corridos, que es lo que entiende el dibujo del texto.
fn tramos(hoja: &Hoja, encima: Option<&Range<usize>>, t: &Tema) -> Vec<(Range<usize>, HighlightStyle)> {
    let mut cortes = vec![];
    cortes.extend(hoja.estilos.iter().flat_map(|(r, _)| [r.start, r.end]));
    cortes.extend(hoja.cosas.iter().flat_map(|(r, _)| [r.start, r.end]));
    cortes.sort_unstable();
    cortes.dedup();
    let adentro = |r: &Range<usize>, i: usize| r.contains(&i);
    cortes
        .windows(2)
        .filter_map(|w| {
            let e = hoja.estilos.iter().find(|(r, _)| adentro(r, w[0])).map(|x| x.1);
            let cosa = hoja.cosas.iter().find(|(r, _)| adentro(r, w[0])).map(|x| &x.1);
            if e.is_none() && cosa.is_none() {
                return None;
            }
            let Estilo {
                negrita,
                cursiva,
                tachado,
                codigo,
            } = e.unwrap_or_default();
            // Un archivo se subraya apenas: hay muchos, y en color la respuesta parecería una lista de enlaces.
            let raya = match cosa {
                Some(_) if encima.is_some_and(|r| adentro(r, w[0])) => Some(None),
                Some(Cosa::Ruta { .. }) if hoja.antes != ENCABEZADO => Some(Some(t.tenue)),
                _ => None,
            };
            let estilo = HighlightStyle {
                color: matches!(cosa, Some(Cosa::Web(_))).then_some(t.acento),
                font_weight: negrita.then_some(FontWeight::SEMIBOLD),
                font_style: cursiva.then_some(FontStyle::Italic),
                background_color: codigo.then_some(t.encima),
                underline: raya.map(|color| UnderlineStyle {
                    thickness: px(1.),
                    color,
                    wavy: false,
                }),
                strikethrough: tachado.then_some(StrikethroughStyle {
                    thickness: px(1.),
                    ..Default::default()
                }),
                fade_out: None,
            };
            Some((w[0]..w[1], estilo))
        })
        .collect()
}

impl Element for Letra {
    type RequestLayoutState = ();
    type PrepaintState = Hitbox;

    fn id(&self) -> Option<ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }
    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        ins: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        self.texto.request_layout(id, ins, window, cx)
    }
    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        ins: Option<&InspectorElementId>,
        caja: Bounds<Pixels>,
        e: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Hitbox {
        self.texto.prepaint(id, ins, caja, e, window, cx);
        window.insert_hitbox(caja, HitboxBehavior::Normal)
    }
    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        caja: Bounds<Pixels>,
        _: &mut (),
        hitbox: &mut Hitbox,
        window: &mut Window,
        cx: &mut App,
    ) {
        let plano = self.texto.layout().clone();
        plano.paint_background(window, cx).ok();
        if let Some(r) = &self.sel {
            pintar_seleccion(&plano, r, self.color, window);
        }
        plano.paint_foreground(window, cx).ok();
        let sobre = !self.hoja.cosas.is_empty()
            && plano.index_for_position(window.mouse_position()).is_ok_and(|i| {
                let hay = |(r, _): &(Range<usize>, Cosa)| r.contains(&i);
                self.hoja.cosas.iter().any(hay)
            });
        window.set_cursor_style(if sobre { CursorStyle::PointingHand } else { CursorStyle::IBeam }, hitbox);
        self.registro.borrow_mut().push(Dibujada {
            clave: self.clave,
            hoja: self.hoja.clone(),
            plano,
            caja: caja.intersect(&window.content_mask().bounds),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cada_hoja_toma_su_parte_de_la_seleccion() {
        let h = Hoja::llana(1, "año nuevo", "");
        let l = |m, byte| Lugar { hoja: (m, 0, 1), byte };
        assert_eq!(parte(&h, (2, 0, 1), (l(1, 3), l(3, 1))), Some(0..10));
        assert_eq!(parte(&h, (2, 0, 1), (l(2, 5), l(2, 99))), Some(5..10));
        assert_eq!(parte(&h, (2, 0, 1), (l(1, 0), l(2, 2))), Some(0..1), "no parte la ñ");
        assert_eq!(parte(&h, (2, 0, 1), (l(3, 0), l(4, 0))), None);
        assert!(l(1, 9) < l(2, 0));
    }
}
