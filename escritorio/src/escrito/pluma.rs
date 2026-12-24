//! Cómo se dibuja el Markdown ya leído.
use std::rc::Rc;

use gpui::{
    AnyElement, App, Div, FontWeight, InteractiveElement, IntoElement, ParentElement, SharedString, StatefulInteractiveElement, Styled,
    div, prelude::FluentBuilder, relative,
};
use pulldown_cmark::Alignment;

use super::{
    Cual, Seleccion,
    markdown::{Hoja, Item, Nodo},
    texto::Letra,
};
use crate::{
    medida::med,
    piezas,
    tema::Tema,
    ventana::{cartel, icono},
};

/// Dibuja con la selección de quien muestra el texto, y su tamaño de letra.
pub struct Pluma<'a> {
    pub marca: &'a Seleccion,
    pub letra: f32,
}

pub fn letra_chica(letra: f32) -> gpui::Rems {
    med((letra - 1.5).max(10.))
}

impl Pluma<'_> {
    pub fn hoja(&self, c: Cual, h: &Rc<Hoja>, t: &Tema) -> Letra {
        let clave = (c.0, c.1, h.n);
        let encima = self.marca.encima.as_ref().filter(|(k, _)| *k == clave).map(|(_, r)| r);
        Letra::new(clave, h.clone(), self.marca.marcado(), encima, self.marca.registro.clone(), t)
    }

    pub fn nodos(&self, c: Cual, nodos: &[Nodo], cx: &App) -> Div {
        div().flex().flex_col().gap_3().children(nodos.iter().map(|n| self.nodo(c, n, cx)))
    }

    fn nodo(&self, c: Cual, n: &Nodo, cx: &App) -> AnyElement {
        let t = cx.global::<Tema>();
        let base = self.letra;
        match n {
            Nodo::Parrafo(h) => div().child(self.hoja(c, h, t)).into_any_element(),
            Nodo::Titulo(nivel, h) => {
                let por = [1.45, 1.25, 1.1].get(*nivel as usize - 1).copied().unwrap_or(1.);
                div()
                    .pt_2()
                    .text_size(med(base * por))
                    .line_height(relative(1.3))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.hoja(c, h, t))
                    .into_any_element()
            }
            Nodo::Codigo(h) => self.codigo(c, h, t),
            Nodo::Cita(v) => div()
                .pl_3()
                .border_l_2()
                .border_color(t.linea)
                .text_color(t.apagado)
                .child(self.nodos(c, v, cx))
                .into_any_element(),
            Nodo::Lista { desde, items } => self.lista(c, *desde, items, cx),
            Nodo::Tabla { columnas, filas } => self.tabla(c, columnas, filas, t),
            Nodo::Raya => div().h(med(1.)).my_2().bg(t.linea).into_any_element(),
        }
    }

    fn codigo(&self, c: Cual, h: &Rc<Hoja>, t: &Tema) -> AnyElement {
        let (grupo, texto) = (SharedString::from(format!("codigo-{}-{}-{}", c.0, c.1, h.n)), h.texto.clone());
        let copiar = piezas::accion_flotante("copiar", "copiar", t.apagado, t)
            .tooltip(cartel(tr!("Copiar el código")))
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, _, cx| crate::portapapeles::copiar(texto.to_string(), cx));
        let codigo = div()
            .id("rollo")
            .overflow_x_scroll()
            .restrict_scroll_to_axis()
            .px_3()
            .py_2()
            .whitespace_nowrap()
            .child(div().flex_none().child(self.hoja(c, h, t)));
        div()
            .id(grupo.clone())
            .group(grupo.clone())
            .relative()
            .rounded_md()
            .bg(t.encima)
            .font_family(t.fuente.family.clone())
            .text_size(letra_chica(self.letra))
            .child(codigo)
            .child(
                div()
                    .absolute()
                    .top_1()
                    .right_1()
                    .invisible()
                    .group_hover(grupo, |d| d.visible())
                    .child(copiar),
            )
            .into_any_element()
    }

    fn lista(&self, c: Cual, desde: Option<u64>, items: &[Item], cx: &App) -> AnyElement {
        let (t, base) = (cx.global::<Tema>(), self.letra);

        let filas = items.iter().enumerate().map(|(i, it)| {
            let marca = match (it.hecho, desde) {
                (Some(si), _) => {
                    let caja = div()
                        .mt(med(base * 0.25))
                        .size(med(14.))
                        .rounded(med(3.))
                        .border_1()
                        .border_color(t.apagado);
                    caja.when(si, |d| d.child(icono("tilde", t.acento).size(med(12.))))
                        .into_any_element()
                }
                (_, Some(n)) => format!("{}.", n + i as u64).into_any_element(),
                _ => "•".into_any_element(),
            };
            div()
                .flex()
                .gap_2()
                .child(div().flex_none().min_w(med(base * 1.2)).text_color(t.apagado).child(marca))
                .child(self.nodos(c, &it.nodos, cx).flex_1().min_w_0().gap_1())
        });
        div().flex().flex_col().gap_1().children(filas).into_any_element()
    }

    fn tabla(&self, c: Cual, columnas: &[Alignment], filas: &[Vec<Rc<Hoja>>], t: &Tema) -> AnyElement {
        let base = self.letra;

        // Cada columna se lleva un ancho según su celda más larga, con un piso y un techo para que ninguna aplaste al resto.
        let largo = |i: usize| {
            let celdas = filas.iter().filter_map(|f| f.get(i));
            celdas.map(|h| h.texto.chars().count()).max().unwrap_or(0).clamp(6, 40) as f32
        };
        let largos: Vec<f32> = (0..columnas.len()).map(largo).collect();
        let total: f32 = largos.iter().sum();
        // Lo menos que mide cada una: con eso no se parten las palabras, y si no entran todas la tabla corre de costado.
        let piso = |j: usize| med(largos.get(j).copied().unwrap_or(6.).min(16.) * base * 0.62 + 24.);
        let menos = (0..largos.len()).map(piso).fold(med(0.), |a, b| a + b);
        let n = filas[0].first().map_or(0, |h| h.n);
        let filas = filas.iter().enumerate().map(|(i, f)| {
            let celdas = f.iter().enumerate().map(|(j, h)| {
                div()
                    .flex_basis(relative(largos.get(j).copied().unwrap_or(6.) / total))
                    .min_w(piso(j))
                    .px_3()
                    .py_1()
                    .map(|d| match columnas.get(j) {
                        Some(Alignment::Right) => d.text_right(),
                        Some(Alignment::Center) => d.text_center(),
                        _ => d,
                    })
                    .child(self.hoja(c, h, t))
            });
            div()
                .flex()
                .when(i == 0, |d| d.font_weight(FontWeight::SEMIBOLD).bg(t.encima))
                .when(i > 0, |d| d.border_t_1().border_color(t.linea))
                .children(celdas)
        });
        div()
            .rounded_md()
            .border_1()
            .border_color(t.linea)
            .id(SharedString::from(format!("tabla-{}-{}-{n}", c.0, c.1)))
            .overflow_x_scroll()
            .restrict_scroll_to_axis()
            .child(div().w_full().min_w(menos).children(filas))
            .into_any_element()
    }
}
