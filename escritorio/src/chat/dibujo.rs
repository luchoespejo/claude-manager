//! Cómo se ve cada fila de la conversación.
use std::rc::Rc;

use super::{
    Chat, Lectura,
    herramienta::{Detalle, Tono},
    hilo::{Contenido, Fila},
    reductor::Bloque,
};
use crate::{
    escrito::{Cual, Pluma, letra_chica, markdown::Hoja},
    medida::med,
    tema::Tema,
    ventana::{cartel, icono},
};
use gpui::{
    AnyElement, Context, Div, FontWeight, InteractiveElement, IntoElement, ObjectFit, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, StyledImage, Window, div, img, prelude::FluentBuilder, relative,
};

impl Chat {
    pub(super) fn fila(&mut self, i: usize, _: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(f) = self.filas.get(i).cloned() else {
            return div().into_any_element();
        };
        let x = self.contenido(&f);
        let imagenes = match &f {
            Fila::Usuario(m) => self.imagenes_de(*m, cx),
            _ => vec![],
        };
        let t = cx.global::<Tema>();
        let adentro = match (&f, x.as_deref()) {
            (Fila::Anteriores(n), _) => linea(
                "anteriores",
                false,
                if *n == 1 {
                    tr!("1 turno anterior").into()
                } else {
                    trf!("{n} turnos anteriores", "{n} earlier turns")
                },
                t,
            )
            .on_click(cx.listener(|c, _, _, cx| c.mostrar_todos(cx)))
            .into_any_element(),
            (Fila::Plegado(id, texto), _) => {
                let id = *id;
                linea(("plegado", id), false, texto.clone(), t)
                    .on_click(cx.listener(move |c, _, _, cx| c.turno(id, true, cx)))
                    .into_any_element()
            }
            (Fila::Plegar(id), _) => {
                let id = *id;
                linea(("plegar", id), true, tr!("Plegar turno"), t)
                    .on_click(cx.listener(move |c, _, _, cx| c.turno(id, false, cx)))
                    .into_any_element()
            }
            (Fila::Usuario(m), Some(Contenido::Llano(h, corto))) => self.usuario((*m, 0), h, *corto, imagenes, cx).into_any_element(),
            (Fila::Interno(m, nombre), Some(Contenido::Llano(h, corto))) => {
                let c = (*m, 0);
                let abierta = self.desplegadas.contains(&c);
                div()
                    .child(linea(("interno", *m), abierta, *nombre, t).on_click(cx.listener(move |x, _, _, cx| x.alternar(c, cx))))
                    .when(abierta, |d| {
                        let texto = caja_codigo(t).text_color(t.apagado).child(self.pluma(cx).hoja(c, h, t));
                        d.child(texto.when(*corto, |d| d.child(ver_todo(c, t, cx))))
                    })
                    .into_any_element()
            }
            (Fila::Texto(c), Some(Contenido::Nodos(nodos))) => self.pluma(cx).nodos(*c, nodos, cx).into_any_element(),
            (Fila::Herramienta(c), Some(Contenido::Herramienta(d))) => self.herramienta(*c, d, cx).into_any_element(),
            (Fila::Escribiendo, _) => div()
                .flex()
                .items_center()
                .gap_2()
                .text_color(t.apagado)
                .child(div().size(med(8.)).rounded_full().bg(t.acento).when(self.late, |d| d.opacity(0.35)))
                .child(tr!("Escribiendo…"))
                .into_any_element(),
            (Fila::Final(texto, mal), _) => div()
                .text_color(if *mal { t.mal } else { t.apagado })
                .child(*texto)
                .into_any_element(),
            _ => div().into_any_element(),
        };
        let aire = if matches!(f, Fila::Usuario(_)) { med(10.) } else { med(5.) };
        // La lista ignora los márgenes automáticos de sus filas: el que centra es el de adentro.
        div().w_full().child(columna(cx).py(aire).child(adentro)).into_any_element()
    }

    fn pluma(&self, cx: &gpui::App) -> Pluma<'_> {
        Pluma {
            marca: &self.marca,
            letra: cx.global::<Lectura>().letra,
        }
    }

    fn usuario(&self, c: Cual, h: &Rc<Hoja>, corto: bool, imagenes: Vec<AnyElement>, cx: &Context<Self>) -> Div {
        let t = cx.global::<Tema>();
        div()
            .flex()
            .flex_col()
            .items_end()
            .gap_2()
            .when(!imagenes.is_empty(), |d| {
                d.child(div().flex().flex_wrap().justify_end().gap_2().children(imagenes))
            })
            .when(!h.texto.is_empty(), |d| {
                d.child(
                    div()
                        .max_w(relative(0.8))
                        .px_4()
                        .py_2()
                        .rounded_xl()
                        .bg(t.elegido)
                        .child(self.pluma(cx).hoja(c, h, t))
                        .when(corto, |d| d.child(ver_todo(c, t, cx))),
                )
            })
    }

    fn imagenes_de(&mut self, m: u64, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let i = self.estado.mensajes.binary_search_by_key(&m, |m| m.id);
        let nombres = i.map(|i| self.estado.mensajes[i].imagenes.clone()).unwrap_or_default();
        let imagenes: Vec<_> = nombres.iter().map(|n| self.miniatura(n, cx)).collect();
        let t = cx.global::<Tema>();
        let una = |(i, x): (usize, Option<std::sync::Arc<gpui::Image>>)| match x {
            Some(x) => {
                let grande = x.clone();
                img(gpui::ImageSource::Image(x))
                    .id(("imagen", (m << 16) | i as u64))
                    .max_w(med(220.))
                    .h(med(160.))
                    .object_fit(ObjectFit::Contain)
                    .rounded_lg()
                    .cursor_pointer()
                    .tooltip(cartel(tr!("Ver en grande")))
                    .on_click(cx.listener(move |c, _, _, cx| {
                        c.grande = Some(grande.clone());
                        cx.notify();
                    }))
                    .into_any_element()
            }
            // Del historial no se sabe qué archivo era: queda la marca, que es lo que hace falta para entender el mensaje.
            None => div()
                .px_3()
                .py_1()
                .rounded_lg()
                .bg(t.encima)
                .text_color(t.apagado)
                .child(trf!("Imagen #{}", "Image #{}", i + 1))
                .into_any_element(),
        };
        imagenes.into_iter().enumerate().map(una).collect()
    }

    fn herramienta(&self, c: Cual, d: &Detalle, cx: &Context<Self>) -> Div {
        let t = cx.global::<Tema>();
        let abierta = self.desplegadas.contains(&c);
        let Some(Bloque::Herramienta { id, nombre, .. }) = self.bloque(c) else {
            return div();
        };
        let estado = match self.estado.salidas.get(id) {
            Some(s) if s.error => Some((tr!("falló"), t.mal)),
            // Con el turno cerrado ya no va a llegar nada: decir «en curso» sería mentira.
            None if self.trabajando() => Some((tr!("en curso…"), t.apagado)),
            _ => None,
        };
        let encima = t.encima;
        let cabeza = div()
            .id(("herramienta", (c.0 << 16) | c.1 as u64))
            .flex()
            .items_center()
            .gap_2()
            .px_2()
            .py_1()
            .rounded_md()
            .cursor_pointer()
            .hover(move |d| d.bg(encima))
            .child(icono(if abierta { "abajo" } else { "derecha" }, t.apagado))
            .child(div().flex_none().font_weight(FontWeight::SEMIBOLD).child(nombre.clone()))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .font_family(t.fuente.family.clone())
                    .text_size(letra_chica(cx.global::<Lectura>().letra))
                    .text_color(t.apagado)
                    .child(self.pluma(cx).hoja(c, &d.resumen, t)),
            )
            .children(estado.map(|(e, color)| div().flex_none().text_size(med(12.)).text_color(color).child(e)))
            .on_click(cx.listener(move |x, e: &gpui::ClickEvent, _, cx| {
                // Arrastrar para seleccionar también termina en un clic.
                if !x.hay_seleccion() && !e.is_right_click() {
                    x.alternar(c, cx)
                }
            }));
        let partes = d.partes.iter().map(|(tono, h)| {
            let (fondo, color) = match tono {
                Tono::Menos => (t.mal.opacity(0.12), t.texto),
                Tono::Mas => (t.bien.opacity(0.12), t.texto),
                Tono::Codigo => (t.encima, t.texto),
                Tono::Salida => (gpui::transparent_black(), t.apagado),
            };
            let letra = self.pluma(cx).hoja(c, h, t);
            div().px_3().py_2().bg(fondo).text_color(color).child(letra)
        });
        div().child(cabeza).when(abierta && !d.partes.is_empty(), |x| {
            let caja = div()
                .ml_6()
                .mt_1()
                .rounded_md()
                .border_1()
                .border_color(t.linea)
                .overflow_hidden()
                .font_family(t.fuente.family.clone())
                .text_size(letra_chica(cx.global::<Lectura>().letra))
                .children(partes);
            x.child(caja.when(d.recortado, |x| x.child(ver_todo(c, t, cx))))
        })
    }
}

/// La columna de lectura, centrada. La usan el hilo y la caja de abajo, así quedan alineados.
pub fn columna(cx: &gpui::App) -> Div {
    let ancho = cx.global::<Lectura>().ancho;
    // El margen deja lugar al mapa de la derecha.
    div().mx_auto().w_full().max_w(med(ancho + 64.)).px(med(32.))
}

fn caja_codigo(t: &Tema) -> Div {
    div().mt_1().px_3().py_2().rounded_md().bg(t.encima)
}

/// Un renglón que se abre o se cierra.
fn linea(id: impl Into<gpui::ElementId>, abierta: bool, texto: impl Into<SharedString>, t: &Tema) -> gpui::Stateful<Div> {
    let (encima, tinta) = (t.encima, t.texto);
    div()
        .id(id)
        .flex()
        .items_center()
        .gap_2()
        .px_2()
        .py(med(3.))
        .rounded_md()
        .cursor_pointer()
        .text_size(med(12.5))
        .text_color(t.apagado)
        .hover(move |d| d.bg(encima).text_color(tinta))
        .child(icono(if abierta { "abajo" } else { "derecha" }, t.apagado))
        .child(div().min_w_0().truncate().child(texto.into()))
}

fn ver_todo(c: Cual, t: &Tema, cx: &Context<Chat>) -> impl IntoElement + use<> {
    let tinta = t.texto;
    div()
        .id(("ver-todo", (c.0 << 16) | c.1 as u64))
        .px_3()
        .py_1()
        .text_size(med(12.))
        .text_color(t.acento)
        .cursor_pointer()
        .hover(move |d| d.text_color(tinta))
        .child(tr!("Ver todo"))
        .on_click(cx.listener(move |x, _, _, cx| x.ver_todo(c, cx)))
}
