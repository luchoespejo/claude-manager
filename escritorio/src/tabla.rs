//! Una lista larga partida en grupos que se pliegan, con columnas y con el detalle de una al lado. La usan los pull requests y las tarjetas
//! de Jira. Acá está lo común (las medidas, el marco, plegar, recorrer con el teclado, qué columnas entran); lo que lleva cada celda lo
//! dibuja cada pantalla.
use std::collections::HashSet;

use gpui::{
    Div, FontWeight, Hsla, InteractiveElement, ListAlignment, ListState, ParentElement, SharedString, Stateful, Styled, div,
    prelude::FluentBuilder, px,
};

use crate::{medida::med, tema::Tema, ventana::icono};

const AL_LADO: f32 = 980.; // desde este ancho, el detalle va al lado de la lista
const TITULO: f32 = 280.; // lo menos que mide la primera columna, la del nombre

pub struct Columna {
    pub id: &'static str,
    pub titulo: &'static str,
    pub ancho: f32,
}

pub struct Grupo {
    pub clave: String,
    pub titulo: SharedString,
    pub cuantas: usize,
    pub color: Option<Hsla>,
}

pub enum Fila {
    Grupo(usize),
    Cosa(usize), // su lugar en la lista de la pantalla
}

pub struct Tabla {
    pub estado: ListState,
    pub grupos: Vec<Grupo>,
    pub filas: Vec<Fila>,
    pub marcada: Option<usize>, // la cosa en la que está el teclado
    plegados: HashSet<String>,
}

impl Tabla {
    pub fn new() -> Self {
        Self {
            estado: ListState::new(0, ListAlignment::Top, px(400.)),
            grupos: vec![],
            filas: vec![],
            marcada: None,
            plegados: HashSet::new(),
        }
    }

    /// Recibe los grupos en el orden en que se ven, cada uno con sus cosas. Sin título, el grupo no lleva cabeza.
    /// `misma`: se actualizaron los datos y se sigue mirando lo mismo, así que no se vuelve arriba.
    pub fn armar(&mut self, grupos: Vec<(Grupo, Vec<usize>)>, misma: bool) {
        let arriba = self.estado.logical_scroll_top();
        self.filas.clear();
        self.grupos.clear();
        for (g, cosas) in grupos {
            let abierto = !self.plegados.contains(&g.clave);
            if !g.titulo.is_empty() {
                self.filas.push(Fila::Grupo(self.grupos.len()));
            }
            self.grupos.push(g);
            if abierto {
                self.filas.extend(cosas.into_iter().map(Fila::Cosa));
            }
        }
        self.estado.reset(self.filas.len());
        if misma && arriba.item_ix < self.filas.len() {
            self.estado.scroll_to(arriba);
        }
        if self.lugar().is_none() {
            self.marcada = None;
        }
    }

    pub fn abierto(&self, clave: &str) -> bool {
        !self.plegados.contains(clave)
    }

    pub fn plegar(&mut self, clave: &str) {
        if !self.plegados.remove(clave) {
            self.plegados.insert(clave.into());
        }
    }

    fn lugar(&self) -> Option<usize> {
        self.filas
            .iter()
            .position(|f| matches!(f, Fila::Cosa(i) if Some(*i) == self.marcada))
    }

    /// Pasa a la cosa de al lado, salteando los títulos.
    pub fn mover(&mut self, abajo: bool) {
        let cosa = |f: &Fila| match f {
            Fila::Cosa(i) => Some(*i),
            _ => None,
        };
        let aca = self.lugar();
        let va = if abajo {
            let desde = aca.map_or(0, |a| a + 1);
            self.filas.iter().enumerate().skip(desde).find_map(|(n, f)| Some((n, cosa(f)?)))
        } else {
            let hasta = aca.unwrap_or(0);
            self.filas[..hasta].iter().enumerate().rev().find_map(|(n, f)| Some((n, cosa(f)?)))
        };
        if let Some((n, i)) = va {
            self.marcada = Some(i);
            self.estado.scroll_to_reveal_item(n);
        }
    }

    pub fn cabeza(&self, i: usize, t: &Tema) -> Stateful<Div> {
        let g = &self.grupos[i];
        let encima = t.encima;
        div()
            .id(SharedString::from(format!("grupo-{}", g.clave)))
            .w_full()
            .flex()
            .items_center()
            .gap_2()
            .h(med(36.))
            .px_5()
            .cursor_pointer()
            .hover(move |d| d.bg(encima))
            .child(icono(if self.abierto(&g.clave) { "abajo" } else { "derecha" }, t.apagado))
            .children(g.color.map(|c| div().size(med(8.)).flex_none().rounded_full().bg(c)))
            .child(div().min_w_0().truncate().font_weight(FontWeight::SEMIBOLD).child(g.titulo.clone()))
            .child(
                div()
                    .flex_none()
                    .text_size(med(12.))
                    .text_color(t.apagado)
                    .child(g.cuantas.to_string()),
            )
    }
}

/// Cómo se reparte el ancho. Sin lista: no entra con el detalle, que la reemplaza.
pub struct Medidas {
    pub lista: Option<f32>,
    pub detalle: f32,
}

impl Medidas {
    pub fn new(ancho: f32, con_detalle: bool) -> Self {
        let al_lado = ancho >= AL_LADO;
        let detalle = if al_lado { (ancho * 0.5).min(860.) } else { ancho };
        let lista = match (con_detalle, al_lado) {
            (false, _) => Some(ancho),
            (true, true) => Some(ancho - detalle),
            _ => None,
        };
        Self { lista, detalle }
    }
}

/// La pantalla entera: de qué es, los filtros, y abajo la lista con el detalle.
pub fn pantalla(cabeza: Div, filtros: Div, lista: Option<Div>, detalle: Option<Div>, m: &Medidas, t: &Tema) -> Div {
    let borde = if lista.is_some() { t.linea } else { gpui::transparent_black() };
    let adentro = div()
        // El clic en una fila no le saca el foco al buscador: si no, después de un menú no se podría seguir escribiendo.
        .on_any_mouse_down(|_, window, _| window.prevent_default())
        .size_full()
        .flex()
        .flex_col()
        .child(cabeza)
        .child(filtros)
        .child(
            div()
                .flex()
                .flex_1()
                .min_h_0()
                .children(lista.map(|l| div().flex_1().min_w_0().child(l)))
                .children(detalle.map(|d| d.w(med(m.detalle)).flex_none().border_l_1().border_color(borde))),
        );
    div().size_full().text_size(med(13.)).child(adentro)
}

/// De qué es la pantalla y qué tan nuevo es lo que se ve. Los controles se agregan después.
pub fn cabecera(titulo: impl Into<SharedString>, antes: Option<Div>, cuando: String, t: &Tema) -> Div {
    let nombre = div().text_size(med(16.)).font_weight(FontWeight::SEMIBOLD);
    div()
        .flex()
        .flex_none()
        .items_center()
        .flex_wrap() // en una ventana angosta los controles pasan abajo, en vez de cortarse
        .gap_x_3()
        .gap_y_1()
        .min_h(med(56.))
        .py_3()
        .pl_5()
        .pr_3()
        .children(antes)
        .child(nombre.min_w_0().truncate().child(titulo.into()))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(med(12.))
                .text_color(t.apagado)
                .child(cuando),
        )
}

/// El renglón de los filtros y el buscador.
pub fn barra(t: &Tema) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap_5()
        .h(med(46.))
        .pl_5()
        .pr_3()
        .border_b_1()
        .border_color(t.linea)
}

/// Lo de arriba del detalle: el título, los datos y lo que se puede hacer.
pub fn cabeza_detalle(t: &Tema) -> Div {
    div()
        .flex()
        .flex_col()
        .flex_none()
        .gap_2()
        .px_5()
        .py_4()
        .border_b_1()
        .border_color(t.linea)
        .text_size(med(12.5))
}

pub fn titulo_detalle(titulo: String, volver: Option<Stateful<Div>>) -> Div {
    let texto = div().text_size(med(16.)).font_weight(FontWeight::SEMIBOLD).child(titulo);
    div()
        .flex()
        .items_start()
        .gap_2()
        .children(volver)
        .child(texto.flex_1().min_w_0().py(med(2.)))
}

/// Las columnas que entran en ese ancho. Se van las de más a la derecha: están ordenadas por importancia.
pub fn que_entran<'a>(columnas: impl IntoIterator<Item = &'a Columna>, ancho: f32) -> Vec<&'a Columna> {
    let mut queda = ancho - TITULO - 40.;
    let mut v = vec![];
    for c in columnas {
        queda -= c.ancho + 12.;
        if queda < 0. {
            break;
        }
        v.push(c);
    }
    v
}

pub fn celda(ancho: f32) -> Div {
    div().w(med(ancho)).flex_none().overflow_hidden()
}

/// Los títulos de las columnas. Se quedan arriba al correr la lista.
pub fn titulos(primero: &'static str, columnas: &[&Columna], t: &Tema) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap_3()
        .h(med(30.))
        .px_5()
        .border_b_1()
        .border_color(t.linea)
        .text_size(med(12.))
        .text_color(t.apagado)
        .child(div().flex_1().min_w_0().child(primero))
        .children(columnas.iter().map(|c| celda(c.ancho).child(tr!(c.titulo))))
}

/// Una aclaración sobre lo que no se ve.
pub fn al_pie(texto: &'static str, t: &Tema) -> Div {
    div()
        .flex_none()
        .px_5()
        .py_2()
        .border_t_1()
        .border_color(t.linea)
        .text_size(med(12.))
        .text_color(t.apagado)
        .child(texto)
}

/// El renglón de una cosa: alto fijo y dos líneas. `marcado` es donde está el teclado; `abierto`, el que se ve al lado.
pub fn renglon(id: impl Into<gpui::ElementId>, abierto: bool, marcado: bool, t: &Tema) -> Stateful<Div> {
    let (encima, elegido, acento) = (t.encima, t.elegido, t.acento);
    div()
        .id(id)
        .w_full()
        .flex()
        .items_center()
        .gap_3()
        .h(med(52.))
        .px_5()
        .border_l_2()
        .border_color(if marcado { acento } else { gpui::transparent_black() })
        .cursor_pointer()
        .map(|d| if abierto { d.bg(elegido) } else { d.hover(move |d| d.bg(encima)) })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grupo(clave: &str, cosas: Vec<usize>) -> (Grupo, Vec<usize>) {
        let g = Grupo {
            clave: clave.into(),
            titulo: clave.to_string().into(),
            cuantas: cosas.len(),
            color: None,
        };
        (g, cosas)
    }

    #[test]
    fn el_teclado_saltea_titulos_y_grupos_plegados() {
        let mut t = Tabla::new();
        let grupos = || vec![grupo("a", vec![0, 2]), grupo("b", vec![1]), grupo("c", vec![3])];
        t.armar(grupos(), false);
        let mut vistas = vec![];
        for _ in 0..5 {
            t.mover(true);
            vistas.push(t.marcada.unwrap());
        }
        assert_eq!(vistas, [0, 2, 1, 3, 3]);
        t.plegar("b");
        t.armar(grupos(), true);
        t.mover(false);
        assert_eq!(t.marcada, Some(2));
        t.plegar("a");
        t.armar(grupos(), true);
        assert_eq!(t.marcada, None, "lo marcado quedó adentro de un grupo plegado");
    }

    #[test]
    fn sin_lugar_el_detalle_reemplaza_a_la_lista() {
        let m = |ancho, con| {
            let m = Medidas::new(ancho, con);
            (m.lista, m.detalle)
        };
        assert_eq!(m(700., false).0, Some(700.));
        assert_eq!(m(700., true), (None, 700.));
        assert_eq!(m(1000., true), (Some(500.), 500.));
        assert_eq!(m(2400., true), (Some(1540.), 860.));
    }

    #[test]
    fn sin_lugar_se_van_las_ultimas_columnas() {
        let c = |id| Columna {
            id,
            titulo: id,
            ancho: 100.,
        };
        let todas = [c("a"), c("b"), c("c")];
        let ids = |ancho| que_entran(&todas, ancho).iter().map(|c| c.id).collect::<Vec<_>>();
        assert_eq!(ids(1000.), ["a", "b", "c"]);
        assert_eq!(ids(560.), ["a", "b"]);
        assert!(ids(300.).is_empty());
    }
}
