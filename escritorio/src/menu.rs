//! El menú del clic derecho, con un nivel de submenú. Se maneja con el mouse o con flechas, Enter y Esc.
use std::rc::Rc;

use gpui::{
    AnyElement, Context, EventEmitter, FocusHandle, Hsla, InteractiveElement, IntoElement, KeyDownEvent, MouseButton, ParentElement,
    Pixels, Point, Render, SharedString, StatefulInteractiveElement, Styled, Window, anchored, deferred, div, prelude::FluentBuilder, px,
};

use crate::{
    medida::med,
    tema::Tema,
    ventana::{Ventana, icono},
};

pub type Accion = Rc<dyn Fn(&mut Ventana, &mut Window, &mut Context<Ventana>)>;

#[derive(Clone)]
enum Hace {
    Accion(Accion),
    Sub(Vec<Item>),
}

#[derive(Clone)]
pub struct Item {
    texto: SharedString,
    icono: Option<&'static str>,
    color: Option<Hsla>,
    tecla: &'static str,
    peligro: bool,
    apagado: bool,
    raya: bool,
    hace: Hace,
}

impl Item {
    pub fn new(texto: impl Into<SharedString>, hace: impl Fn(&mut Ventana, &mut Window, &mut Context<Ventana>) + 'static) -> Self {
        Self::con(texto.into(), Hace::Accion(Rc::new(hace)))
    }

    pub fn sub(texto: impl Into<SharedString>, items: Vec<Item>) -> Self {
        Self::con(texto.into(), Hace::Sub(items))
    }

    fn con(texto: SharedString, hace: Hace) -> Self {
        Self {
            texto,
            icono: None,
            color: None,
            tecla: "",
            peligro: false,
            apagado: false,
            raya: false,
            hace,
        }
    }

    pub fn icono(self, i: &'static str) -> Self {
        Self { icono: Some(i), ..self }
    }
    pub fn color(self, c: Hsla) -> Self {
        Self { color: Some(c), ..self }
    }
    pub fn tecla(self, tecla: &'static str) -> Self {
        Self { tecla, ..self }
    }
    pub fn peligro(self) -> Self {
        Self { peligro: true, ..self }
    }
    /// Se ve pero no se puede elegir: así el menú tiene siempre las mismas opciones en el mismo lugar.
    pub fn apagado(self, apagado: bool) -> Self {
        Self { apagado, ..self }
    }
    pub fn marcado(self, si: bool) -> Self {
        Self {
            icono: si.then_some("tilde"),
            ..self
        }
    }
    /// Lleva una línea arriba.
    pub fn raya(self) -> Self {
        Self { raya: true, ..self }
    }
}

pub enum Eleccion {
    Cerrar,
    Hacer(Accion),
}

pub struct Menu {
    pub foco: FocusHandle,
    donde: Point<Pixels>,
    titulo: SharedString,
    items: Vec<Item>,
    marcada: Option<usize>,
    hija: Option<Option<usize>>, // Some = el submenú de la marcada está abierto, con su marcada
}
impl EventEmitter<Eleccion> for Menu {}

fn mover(items: &[Item], desde: Option<usize>, abajo: bool) -> Option<usize> {
    let n = items.len();
    let paso = if abajo { 1 } else { n.saturating_sub(1) };
    let mut i = desde.unwrap_or(if abajo { n.saturating_sub(1) } else { 0 });
    for _ in 0..n {
        i = (i + paso) % n;
        if !items[i].apagado {
            return Some(i);
        }
    }
    None
}

impl Menu {
    pub fn new(titulo: impl Into<SharedString>, items: Vec<Item>, donde: Point<Pixels>, cx: &mut Context<Self>) -> Self {
        Self {
            foco: cx.focus_handle(),
            donde,
            titulo: titulo.into(),
            items,
            marcada: None,
            hija: None,
        }
    }

    fn hijas(&self) -> &[Item] {
        match self.marcada.map(|i| &self.items[i].hace) {
            Some(Hace::Sub(h)) => h,
            _ => &[],
        }
    }

    fn hacer(&mut self, i: &Item, cx: &mut Context<Self>) {
        if let (Hace::Accion(a), false) = (&i.hace, i.apagado) {
            cx.emit(Eleccion::Hacer(a.clone()));
        }
    }

    fn tecla(&mut self, e: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        match (e.keystroke.key.as_str(), self.hija) {
            (k @ ("down" | "up"), Some(m)) => self.hija = Some(mover(self.hijas(), m, k == "down")),
            (k @ ("down" | "up"), None) => self.marcada = mover(&self.items, self.marcada, k == "down"),
            ("left" | "escape", Some(_)) => self.hija = None,
            ("escape", None) => cx.emit(Eleccion::Cerrar),
            ("right" | "enter" | "space", None) if !self.hijas().is_empty() => self.hija = Some(mover(self.hijas(), None, true)),
            ("enter" | "space", Some(Some(i))) => {
                let it = self.hijas()[i].clone();
                self.hacer(&it, cx);
            }
            ("enter" | "space", None) => {
                if let Some(i) = self.marcada {
                    let it = self.items[i].clone();
                    self.hacer(&it, cx);
                }
            }
            _ => {}
        }
        cx.stop_propagation(); // con el menú abierto ninguna tecla es para lo de atrás
        cx.notify();
    }

    fn lista(&self, items: &[Item], es_hija: bool, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let marcada = if es_hija { self.hija.flatten() } else { self.marcada };
        let con_marca = items.iter().any(|i| i.icono.is_some() || i.color.is_some());
        let sub = (!es_hija && self.hija.is_some() && !self.hijas().is_empty()).then(|| {
            let hijas = self.lista(self.hijas(), true, cx);
            caja(cx.global::<Tema>()).children(hijas)
        });
        let mut sub = sub;
        let t = cx.global::<Tema>();
        let mut v = vec![];
        for (i, it) in items.iter().enumerate() {
            if it.raya {
                v.push(div().h(med(1.)).my_1().flex_none().bg(t.linea).into_any_element());
            }
            let tinta = match (it.apagado, it.peligro) {
                (true, _) => t.tenue,
                (_, true) => t.mal,
                _ => t.texto,
            };
            let este = it.clone();
            let marca = div()
                .w(med(16.))
                .flex_none()
                .flex()
                .justify_center()
                .map(|d| match (it.color, it.icono) {
                    (Some(c), _) => d.child(div().size(med(9.)).rounded(med(3.)).bg(c)),
                    (_, Some(ic)) => d.child(icono(ic, if it.peligro { t.mal } else { t.apagado }).size(med(14.))),
                    _ => d,
                });
            let es_sub = matches!(it.hace, Hace::Sub(_));
            v.push(
                div()
                    .id((if es_hija { "hija" } else { "item" }, i))
                    .relative()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap_2()
                    .h(med(30.))
                    .px_2()
                    .rounded_md()
                    .text_color(tinta)
                    .when(!it.apagado, |d| d.cursor_pointer())
                    .when(marcada == Some(i) && !it.apagado, |d| d.bg(t.elegido))
                    .when(con_marca, |d| d.child(marca))
                    .child(div().flex_1().min_w_0().truncate().child(it.texto.clone()))
                    .when(!it.tecla.is_empty(), |d| {
                        d.child(div().flex_none().pl_4().text_size(med(11.)).text_color(t.apagado).child(it.tecla))
                    })
                    .when(es_sub, |d| d.child(icono("derecha", t.apagado)))
                    .on_hover(cx.listener(move |m, encima: &bool, _, cx| {
                        if *encima {
                            if es_hija {
                                m.hija = Some(Some(i));
                            } else {
                                m.marcada = Some(i);
                                m.hija = (!m.hijas().is_empty()).then_some(None);
                            }
                            cx.notify();
                        }
                    }))
                    .on_click(cx.listener(move |m, _, _, cx| m.hacer(&este, cx)))
                    .when(marcada == Some(i) && es_sub, |d| {
                        d.children(sub.take().map(|s| {
                            let capa = anchored().snap_to_window_with_margin(px(8.)).child(s);
                            div().absolute().left_full().top(med(-5.)).child(deferred(capa).priority(4))
                        }))
                    })
                    .into_any_element(),
            );
        }
        v
    }
}

fn caja(t: &Tema) -> gpui::Div {
    div()
        .occlude()
        .min_w(med(220.))
        .max_w(med(360.))
        .flex()
        .flex_col()
        .p_1()
        .rounded_lg()
        .bg(t.flota)
        .border_1()
        .border_color(t.linea_flota)
        .shadow_lg()
        .text_color(t.texto)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
}

impl Render for Menu {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let items = self.lista(&self.items, false, cx);
        let t = cx.global::<Tema>();
        let titulo = div()
            .px_2()
            .py_1()
            .truncate()
            .text_size(med(11.))
            .text_color(t.apagado)
            .child(self.titulo.clone());
        let caja = caja(t)
            .track_focus(&self.foco)
            .on_key_down(cx.listener(Self::tecla))
            .child(titulo)
            .children(items);
        deferred(anchored().position(self.donde).snap_to_window_with_margin(px(8.)).child(caja)).priority(3)
    }
}
