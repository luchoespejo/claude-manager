//! Las tareas de un workspace. Las etiquetas se escriben en el texto (#revisar) y sirven para filtrar.
use std::{collections::BTreeSet, ops::Range};

use gpui::{
    AppContext, Context, Div, Entity, EventEmitter, FontWeight, HighlightStyle, InteractiveElement, IntoElement, KeyDownEvent,
    ParentElement, Render, SharedString, StatefulInteractiveElement, Styled, StyledText, Window, div, prelude::FluentBuilder,
};
use serde_json::json;

use super::Pedir;
use crate::{
    api::{Tarea, Workspace},
    campo::Campo,
    medida::med,
    piezas::{accion, apagable, barra, caja, segmento, sin_nada},
    selector::{Elegido, Opcion, Selector},
    tema::{Tema, color},
    ventana::{cartel, icono},
};

#[derive(Clone, Copy, PartialEq)]
enum Filtro {
    Todas,
    Activas,
    Completadas,
}

pub struct Tareas {
    pub campo: Entity<Campo>,
    etiquetas: Entity<Selector>,
    hay_etiquetas: bool,
    filtro: Filtro,
    workspace: Workspace,
    tareas: Vec<Tarea>,     // las de ese workspace
    sesion: Option<String>, // de claude: a la que se le puede escribir una tarea
}
impl EventEmitter<Pedir> for Tareas {}

impl Tareas {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let campo = cx.new(|cx| Campo::new(tr!("Agregá una tarea… (#etiqueta)"), cx));
        let etiquetas = cx.new(|cx| Selector::new(vec![Opcion::new("", tr!("Todas las etiquetas"))], "", cx));
        cx.subscribe(&etiquetas, |_, _, _: &Elegido, cx| cx.notify()).detach();
        cx.observe(&campo, |_, _, cx| cx.notify()).detach();
        Self {
            campo,
            etiquetas,
            hay_etiquetas: false,
            filtro: Filtro::Todas,
            workspace: Workspace::default(),
            tareas: vec![],
            sesion: None,
        }
    }

    pub fn poner(&mut self, w: &Workspace, todas: &[Tarea], sesion: Option<String>, cx: &mut Context<Self>) {
        let suyas: Vec<Tarea> = todas.iter().filter(|t| t.workspace == w.id).cloned().collect();
        let igual = self.tareas == suyas && self.sesion == sesion && self.workspace.id == w.id;
        if igual && self.workspace.name == w.name && self.workspace.color == w.color {
            return;
        }
        self.workspace = w.clone();
        self.sesion = sesion;
        if self.tareas != suyas {
            let hay: BTreeSet<String> = suyas.iter().flat_map(|t| de(&t.text)).collect();
            let mut opciones = vec![Opcion::new("", tr!("Todas las etiquetas"))];
            opciones.extend(hay.iter().map(|e| Opcion::new(e, &format!("#{e}"))));
            self.hay_etiquetas = !hay.is_empty();
            self.etiquetas.update(cx, |s, cx| s.reemplazar(opciones, cx));
            self.tareas = suyas;
        }
        cx.notify();
    }

    fn agregar(&mut self, cx: &mut Context<Self>) {
        let texto = self.campo.read(cx).texto().trim().to_string();
        if texto.is_empty() {
            return;
        }
        self.campo.update(cx, |c, cx| c.poner(String::new(), cx));
        let (ws, campo) = (self.workspace.id.clone(), self.campo.clone());
        cx.emit(Pedir::new(move |v, _, cx| {
            let (campo, texto) = (campo.clone(), texto.clone());
            v.pedir_o(
                "POST",
                "/api/tasks".into(),
                json!({"workspace": ws, "text": texto}),
                // Lo escrito vuelve a la caja, salvo que ya se esté escribiendo otra.
                move |cx| {
                    campo.update(cx, |c, cx| {
                        if c.texto().is_empty() {
                            c.poner(texto, cx)
                        }
                    })
                },
                cx,
            )
        }));
    }

    fn fila(&self, x: &Tarea, i: usize, cx: &Context<Self>) -> impl IntoElement + use<> {
        let t = cx.global::<Tema>();
        let (encima, grupo) = (t.encima, SharedString::from(format!("tarea-{i}")));
        let marcas = etiquetas(&x.text).into_iter().map(|r| {
            (
                r,
                HighlightStyle {
                    color: Some(t.acento),
                    ..Default::default()
                },
            )
        });
        let texto = StyledText::new(x.text.clone()).with_highlights(marcas);
        let (t1, t2, t3, t4) = (x.clone(), x.clone(), x.clone(), x.clone());
        let tilde = div()
            .id(("tilde", i))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(med(28.))
            .cursor_pointer()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(med(16.))
                    .rounded(med(4.))
                    .border_1()
                    .border_color(if x.done { t.bien } else { t.apagado })
                    .when(x.done, |d| d.child(icono("tilde", t.bien).size(med(11.)))),
            )
            .on_click(cx.listener(move |_, _, _, cx| {
                let (ruta, si) = (format!("/api/tasks/{}", t1.id), !t1.done);
                cx.emit(Pedir::new(move |v, _, cx| {
                    v.pedir("PATCH", ruta.clone(), json!({ "done": si }), cx)
                }));
            }));
        // Van encima del texto: si ocuparan lugar, las tareas largas bajarían de renglón antes de tiempo.
        let botones = div()
            .absolute()
            .top_0()
            .right_1()
            .flex()
            .rounded_md()
            .bg(encima)
            .opacity(0.)
            .group_hover(grupo.clone(), |d| d.opacity(1.))
            .children(self.sesion.clone().map(|id| {
                accion(("escribir", i), "enviar", t.apagado, t)
                    .tooltip(cartel(tr!("Escribirla en la sesión, sin mandarla")))
                    .on_click(cx.listener(move |_, _, _, cx| {
                        let (id, texto) = (id.clone(), format!("{} ", sin_etiquetas(&t2.text)));
                        cx.emit(Pedir::new(move |v, window, cx| v.escribir_en(&id, &texto, window, cx)));
                    }))
            }))
            .child(
                accion(("borrar", i), "borrar", t.apagado, t)
                    .tooltip(cartel(tr!("Borrar")))
                    .on_click(cx.listener(move |_, _, _, cx| {
                        let x = t3.clone();
                        cx.emit(Pedir::new(move |v, _, cx| v.borrar_tarea(x.clone(), cx)));
                    })),
            );
        div()
            .id(("tarea", i))
            .group(grupo)
            .relative()
            .flex()
            .flex_none()
            .items_start()
            .px_2()
            .rounded_md()
            .hover(move |d| d.bg(encima))
            .child(tilde)
            .child(
                div()
                    .id(("texto", i))
                    .flex_1()
                    .min_w_0()
                    .py(med(4.))
                    .when(x.done, |d| d.text_color(t.apagado).line_through())
                    .child(texto)
                    .on_click(cx.listener(move |_, e: &gpui::ClickEvent, _, cx| {
                        if e.click_count() == 2 {
                            let x = t4.clone();
                            cx.emit(Pedir::new(move |v, window, cx| v.editar_tarea(&x, window, cx)));
                        }
                    })),
            )
            .child(botones)
    }
}

impl Tareas {
    /// De qué workspace son y cuántas van.
    fn avance(&self, t: &Tema) -> Div {
        let (todas, hechas) = (self.tareas.len(), self.tareas.iter().filter(|x| x.done).count());
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .size(med(8.))
                    .flex_none()
                    .rounded(med(2.))
                    .bg(color(&self.workspace.color, t.acento)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.workspace.name.clone()),
            )
            .child(barra(100. * hechas as f32 / todas.max(1) as f32, t.bien, t).w(med(72.)))
            .child(
                div()
                    .text_size(med(12.))
                    .text_color(t.apagado)
                    .child(trf!("{hechas} de {todas}", "{hechas} of {todas}")),
            )
    }
}

impl Render for Tareas {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let etiqueta = self.etiquetas.read(cx).valor().to_string();
        let va = |x: &&Tarea| {
            let estado = match self.filtro {
                Filtro::Todas => true,
                Filtro::Activas => !x.done,
                Filtro::Completadas => x.done,
            };
            estado && (etiqueta.is_empty() || de(&x.text).any(|e| e == etiqueta))
        };
        let mut vistas: Vec<&Tarea> = self.tareas.iter().filter(va).collect();
        vistas.sort_by_key(|x| x.done); // las hechas, abajo
        let filas: Vec<_> = vistas.iter().enumerate().map(|(i, x)| self.fila(x, i, cx)).collect();
        let campo = caja(&self.campo, false, window, cx);
        let t = cx.global::<Tema>();
        let filtro = |texto: &'static str, f: Filtro| {
            segmento(texto, texto, 0, self.filtro == f, t).on_click(cx.listener(move |x, _, _, cx| {
                x.filtro = f;
                cx.notify();
            }))
        };
        let nada = match (self.tareas.len(), vistas.is_empty()) {
            (0, _) => Some(sin_nada(
                tr!("No hay tareas"),
                tr!("Agregá una y queda a la vista mientras trabajás. Es del workspace, no de la sesión."),
                t,
            )),
            (_, true) => Some(sin_nada(tr!("Nada con este filtro"), tr!("Cambiá el filtro o la etiqueta."), t)),
            _ => None,
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .gap_3()
                    .p_3()
                    .child(self.avance(t))
                    .child(
                        div()
                            .flex()
                            .on_key_down(cx.listener(|x, e: &KeyDownEvent, _, cx| {
                                if e.keystroke.key == "enter" {
                                    x.agregar(cx);
                                    cx.stop_propagation();
                                }
                            }))
                            .child(campo),
                    )
                    .child(
                        div()
                            .flex()
                            .h(med(28.))
                            .p(med(2.))
                            .rounded_md()
                            .bg(t.encima)
                            .child(filtro(tr!("Todas"), Filtro::Todas))
                            .child(filtro(tr!("Activas"), Filtro::Activas))
                            .child(filtro(tr!("Completadas"), Filtro::Completadas)),
                    )
                    .child(apagable(div().flex().child(self.etiquetas.clone()), self.hay_etiquetas)),
            )
            .children(nada)
            .child(
                div()
                    .id("lista-tareas")
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .px_1()
                    .pb_3()
                    .overflow_y_scroll()
                    .children(filas),
            )
    }
}

fn de(texto: &str) -> impl Iterator<Item = String> + '_ {
    etiquetas(texto).into_iter().map(|r| texto[r.start + 1..r.end].to_lowercase())
}

fn sin_etiquetas(texto: &str) -> String {
    let mut sale = String::new();
    let mut desde = 0;
    for r in etiquetas(texto) {
        sale.push_str(&texto[desde..r.start]);
        desde = r.end;
    }
    sale.push_str(&texto[desde..]);
    sale.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Las etiquetas (#algo) de una tarea, y dónde están.
fn etiquetas(t: &str) -> Vec<Range<usize>> {
    let es = |c: char| c.is_alphanumeric() || c == '_' || c == '-';
    let mut v = vec![];
    for (i, _) in t.match_indices('#') {
        let largo = t[i + 1..].find(|c| !es(c)).unwrap_or(t.len() - i - 1);
        if largo > 0 {
            v.push(i..i + 1 + largo);
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn las_etiquetas_llegan_hasta_el_primer_signo() {
        let t = "ver #revisión, y # nada #a-b";
        let v: Vec<_> = etiquetas(t).into_iter().map(|r| &t[r]).collect();
        assert_eq!(v, ["#revisión", "#a-b"]);
    }
}
