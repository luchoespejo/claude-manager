//! Una caja de varios renglones (el mensaje, el commit, las notas): con ajuste de línea, mouse, deshacer y teclas muertas.
use std::{cell::RefCell, ops::Range, rc::Rc};

use gpui::{
    App, Bounds, ClipboardEntry, ClipboardItem, Context, Element, ElementId, ElementInputHandler, Entity, EntityInputHandler, EventEmitter,
    FocusHandle, GlobalElementId, InspectorElementId, InteractiveElement, IntoElement, KeyDownEvent, LayoutId, MouseButton, ParentElement,
    Pixels, Point, Render, ScrollHandle, SharedString, StatefulInteractiveElement, Styled, StyledText, TextLayout, UTF16Selection, Window,
    div, fill, point, prelude::FluentBuilder, px, size,
};

use super::texto::{cerca, pintar_seleccion};
use crate::{
    campo::{a8, a16},
    medida::med,
    tema::Tema,
};

const ALTO_MAX: f32 = 240.;

pub enum Suceso {
    Cambio,
    /// Se pegó algo que no es texto: una imagen o archivos.
    Pegado(ClipboardItem),
}

pub struct Editor {
    pub foco: FocusHandle,
    texto: String,
    guia: SharedString,
    cursor: usize,
    ancla: usize,
    marcado: Option<Range<usize>>, // a medio componer (tecla muerta, IME)
    antes: Vec<(String, usize)>,
    despues: Vec<(String, usize)>,
    tecleando: Option<usize>, // dónde terminó la última letra: lo escrito de corrido se deshace junto
    plano: Rc<RefCell<Option<TextLayout>>>,
    columna: Option<Pixels>, // a la que se quiere volver al cruzar renglones cortos
    rollo: ScrollHandle,
    enter: bool,              // Enter baja de renglón; si no, es de quien tiene la caja
    tope: Option<gpui::Rems>, // hasta dónde crece; sin tope ocupa todo el lugar
    mostrar: bool,            // el cursor se movió: hay que traerlo a la vista
}
impl EventEmitter<Suceso> for Editor {}

fn de_palabra(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

impl Editor {
    pub fn new(guia: &'static str, cx: &mut Context<Self>) -> Self {
        Self {
            foco: cx.focus_handle(),
            texto: String::new(),
            guia: guia.into(),
            cursor: 0,
            ancla: 0,
            marcado: None,
            antes: vec![],
            despues: vec![],
            tecleando: None,
            plano: Rc::default(),
            columna: None,
            rollo: ScrollHandle::new(),
            enter: false,
            tope: Some(med(ALTO_MAX)),
            mostrar: false,
        }
    }

    /// Para escribir largo: Enter baja de renglón.
    pub fn de_renglones(self, tope: Option<gpui::Rems>) -> Self {
        Self { enter: true, tope, ..self }
    }

    /// Cambia todo el texto por otro que no escribió la persona: no se puede deshacer hasta el anterior ni avisa del cambio.
    pub fn cargar(&mut self, texto: String, cx: &mut Context<Self>) {
        (self.antes, self.despues, self.marcado) = (vec![], vec![], None);
        self.texto = texto;
        self.ir(0, false);
        cx.notify();
    }

    pub fn texto(&self) -> &str {
        &self.texto
    }

    pub fn componiendo(&self) -> bool {
        self.marcado.is_some()
    }

    pub fn hay_seleccion(&self) -> bool {
        self.cursor != self.ancla
    }

    pub fn poner(&mut self, texto: String, cx: &mut Context<Self>) {
        self.reemplazar(0..self.texto.len(), &texto, cx);
    }

    /// Deja la caja vacía y sin nada que deshacer: el mensaje ya se mandó.
    pub fn vaciar(&mut self, cx: &mut Context<Self>) -> String {
        let t = std::mem::take(&mut self.texto);
        (self.cursor, self.ancla, self.marcado, self.tecleando) = (0, 0, None, None);
        (self.antes, self.despues) = (vec![], vec![]);
        cx.emit(Suceso::Cambio);
        cx.notify();
        t
    }

    pub fn insertar(&mut self, t: &str, cx: &mut Context<Self>) {
        self.reemplazar(self.seleccion(), t, cx);
    }

    fn seleccion(&self) -> Range<usize> {
        self.cursor.min(self.ancla)..self.cursor.max(self.ancla)
    }

    fn reemplazar(&mut self, r: Range<usize>, nuevo: &str, cx: &mut Context<Self>) {
        let nuevo = nuevo.replace("\r\n", "\n").replace('\r', "\n");
        let nuevo: String = nuevo.chars().filter(|c| !c.is_control() || matches!(c, '\n' | '\t')).collect();
        let sigue =
            r.is_empty() && self.tecleando == Some(r.start) && nuevo.chars().count() == 1 && !nuevo.starts_with(char::is_whitespace);
        if !sigue {
            self.antes.push((self.texto.clone(), self.cursor));
        }
        self.despues.clear();
        self.texto.replace_range(r.clone(), &nuevo);
        self.ir(r.start + nuevo.len(), false);
        self.tecleando = (r.is_empty() && !nuevo.is_empty()).then_some(self.cursor);
        cx.emit(Suceso::Cambio);
        cx.notify();
    }

    fn deshacer(&mut self, rehacer: bool, cx: &mut Context<Self>) {
        let (de, a) = if rehacer {
            (&mut self.despues, &mut self.antes)
        } else {
            (&mut self.antes, &mut self.despues)
        };
        if let Some((t, c)) = de.pop() {
            a.push((std::mem::replace(&mut self.texto, t), self.cursor));
            self.ir(c.min(self.texto.len()), false);
            cx.emit(Suceso::Cambio);
        }
    }

    fn ir(&mut self, a: usize, marcando: bool) {
        self.cursor = a;
        if !marcando {
            self.ancla = a;
        }
        (self.tecleando, self.columna, self.mostrar) = (None, None, true);
    }

    fn izquierda(&self, palabra: bool) -> usize {
        let antes = &self.texto[..self.cursor];
        if !palabra {
            return antes.char_indices().next_back().map_or(0, |(i, _)| i);
        }
        let corte = antes.trim_end_matches(|c| !de_palabra(c));
        corte
            .char_indices()
            .rev()
            .find(|(_, c)| !de_palabra(*c))
            .map_or(0, |(i, c)| i + c.len_utf8())
    }

    fn derecha(&self, palabra: bool) -> usize {
        let resto = &self.texto[self.cursor..];
        if !palabra {
            return self.cursor + resto.chars().next().map_or(0, char::len_utf8);
        }
        let salta = resto.len() - resto.trim_start_matches(|c| !de_palabra(c)).len();
        let fin = resto[salta..].find(|c| !de_palabra(c)).unwrap_or(resto.len() - salta);
        self.cursor + salta + fin
    }

    fn palabra_en(&self, i: usize) -> Range<usize> {
        let d = self.texto[..i].trim_end_matches(de_palabra).len();
        let h = self.texto.len() - self.texto[i..].trim_start_matches(de_palabra).len();
        d..h
    }

    /// Un renglón para arriba o para abajo de los que se ven, no de los escritos.
    fn vertical(&mut self, abajo: bool, marcando: bool) {
        let Some(plano) = self.plano.borrow().clone().filter(|_| !self.texto.is_empty()) else {
            return;
        };
        let Some(p) = plano.position_for_index(self.cursor) else { return };
        let alto = plano.line_height();
        let x = self.columna.unwrap_or(p.x);
        let y = p.y + alto * if abajo { 1.5 } else { -0.5 };
        let a = match y {
            y if y < plano.bounds().top() => 0,
            y if y > plano.bounds().bottom() => self.texto.len(),
            y => cerca(&plano, point(x, y)),
        };
        self.ir(a, marcando);
        self.columna = Some(x);
    }

    /// La punta del renglón que se ve.
    fn punta(&self, fin: bool) -> usize {
        let Some(plano) = self.plano.borrow().clone().filter(|_| !self.texto.is_empty()) else {
            return 0;
        };
        let Some(p) = plano.position_for_index(self.cursor) else {
            return self.cursor;
        };
        let x = if fin {
            plano.bounds().right() + px(9999.)
        } else {
            plano.bounds().left()
        };
        cerca(&plano, point(x, p.y + plano.line_height() / 2.))
    }

    fn tecla(&mut self, e: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let m = &e.keystroke.modifiers;
        let (k, sel) = (e.keystroke.key.as_str(), self.seleccion());
        let mover = match k {
            "left" if !sel.is_empty() && !m.shift => Some(sel.start),
            "right" if !sel.is_empty() && !m.shift => Some(sel.end),
            "left" => Some(self.izquierda(m.control)),
            "right" => Some(self.derecha(m.control)),
            "home" if m.control => Some(0),
            "end" if m.control => Some(self.texto.len()),
            "home" => Some(self.punta(false)),
            "end" => Some(self.punta(true)),
            _ => None,
        };
        if let Some(a) = mover {
            self.ir(a, m.shift);
        } else {
            match k {
                "up" | "down" if !m.control => self.vertical(k == "down", m.shift),
                "enter" if m.shift || (self.enter && !m.control) => self.reemplazar(sel, "\n", cx),
                "backspace" if sel.is_empty() => self.reemplazar(self.izquierda(m.control)..self.cursor, "", cx),
                "delete" if sel.is_empty() => self.reemplazar(self.cursor..self.derecha(m.control), "", cx),
                "backspace" | "delete" => self.reemplazar(sel, "", cx),
                "a" if m.control => (self.ancla, self.cursor) = (0, self.texto.len()),
                "z" if m.control => self.deshacer(m.shift, cx),
                "y" if m.control => self.deshacer(true, cx),
                "c" | "x" if m.control && !sel.is_empty() => {
                    crate::portapapeles::copiar(self.texto[sel.clone()].to_string(), cx);
                    if k == "x" {
                        self.reemplazar(sel, "", cx);
                    }
                }
                "v" if m.control => self.pegar(cx),
                _ => return, // lo demás es del chat: Enter manda, Esc corta
            }
        }
        cx.stop_propagation();
        cx.notify();
    }

    pub fn pegar(&mut self, cx: &mut Context<Self>) {
        let Some(item) = cx.read_from_clipboard() else { return };
        // Una captura copiada puede venir también como texto (su ruta o su HTML): vale la imagen.
        if item.entries().iter().any(|e| !matches!(e, ClipboardEntry::String(_))) {
            cx.emit(Suceso::Pegado(item));
        } else if let Some(t) = item.text() {
            self.insertar(&t, cx);
        }
    }

    fn aprieta(&mut self, p: Point<Pixels>, clics: usize, marcando: bool, cx: &mut Context<Self>) {
        let i = if self.texto.is_empty() {
            0
        } else {
            self.plano.borrow().as_ref().map_or(0, |l| cerca(l, p))
        };
        match clics {
            1 => self.ir(i, marcando),
            2 => {
                let r = self.palabra_en(i);
                (self.ancla, self.cursor) = (r.start, r.end);
            }
            _ => (self.ancla, self.cursor) = (0, self.texto.len()),
        }
        cx.notify();
    }

    fn rango(&self, r: Option<Range<usize>>) -> Range<usize> {
        match (r, &self.marcado) {
            (Some(r), _) => a8(&self.texto, r.start)..a8(&self.texto, r.end),
            (None, Some(m)) => m.clone(),
            _ => self.seleccion(),
        }
    }
}

impl EntityInputHandler for Editor {
    fn text_for_range(
        &mut self,
        r: Range<usize>,
        real: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let b = self.rango(Some(r));
        *real = Some(a16(&self.texto, b.start)..a16(&self.texto, b.end));
        Some(self.texto[b].to_string())
    }
    fn selected_text_range(&mut self, _: bool, _: &mut Window, _: &mut Context<Self>) -> Option<UTF16Selection> {
        let s = self.seleccion();
        Some(UTF16Selection {
            range: a16(&self.texto, s.start)..a16(&self.texto, s.end),
            reversed: self.cursor < self.ancla,
        })
    }
    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.marcado.as_ref().map(|m| a16(&self.texto, m.start)..a16(&self.texto, m.end))
    }
    fn unmark_text(&mut self, _: &mut Window, _: &mut Context<Self>) {
        self.marcado = None;
    }
    fn replace_text_in_range(&mut self, r: Option<Range<usize>>, texto: &str, _: &mut Window, cx: &mut Context<Self>) {
        let r = self.rango(r);
        self.marcado = None;
        self.reemplazar(r, texto, cx);
    }
    fn replace_and_mark_text_in_range(
        &mut self,
        r: Option<Range<usize>>,
        texto: &str,
        _: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let r = self.rango(r);
        let desde = r.start;
        self.reemplazar(r, texto, cx);
        self.marcado = (self.cursor > desde).then_some(desde..self.cursor);
    }
    fn bounds_for_range(&mut self, r: Range<usize>, caja: Bounds<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<Bounds<Pixels>> {
        // Ahí aparece la ventanita del que compone el texto.
        let i = a8(&self.texto, r.start);
        let plano = self.plano.borrow();
        let p = plano
            .as_ref()
            .filter(|_| !self.texto.is_empty())
            .and_then(|l| l.position_for_index(i));
        Some(Bounds::new(p.unwrap_or(caja.origin), size(px(1.), px(20.))))
    }
    fn character_index_for_point(&mut self, _: Point<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        None
    }
}

impl Render for Editor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let visto = if self.texto.is_empty() {
            self.guia.clone()
        } else {
            self.texto.clone().into()
        };
        div()
            .id("editor")
            .track_focus(&self.foco)
            .on_key_down(cx.listener(Self::tecla))
            .w_full()
            .min_h(med(24.))
            .map(|d| match self.tope {
                Some(alto) => d.max_h(alto),
                None => d.h_full(),
            })
            .overflow_y_scroll()
            .track_scroll(&self.rollo)
            .cursor_text()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|c, e: &gpui::MouseDownEvent, window, cx| {
                    window.focus(&c.foco, cx);
                    c.aprieta(e.position, e.click_count, e.modifiers.shift, cx);
                }),
            )
            .on_mouse_move(cx.listener(|c, e: &gpui::MouseMoveEvent, _, cx| {
                if e.pressed_button == Some(MouseButton::Left) {
                    c.aprieta(e.position, 1, true, cx);
                }
            }))
            .child(Papel {
                editor: cx.entity(),
                texto: StyledText::new(visto),
            })
    }
}

/// El texto con su selección, el cursor y la entrada del teclado.
struct Papel {
    editor: Entity<Editor>,
    texto: StyledText,
}

impl Element for Papel {
    type RequestLayoutState = ();
    type PrepaintState = ();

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
        let t = cx.global::<Tema>();
        let color = if self.editor.read(cx).texto.is_empty() {
            t.apagado
        } else {
            t.texto
        };
        let refina = gpui::TextStyleRefinement {
            color: Some(color),
            ..Default::default()
        };
        window.with_text_style(Some(refina), |window| self.texto.request_layout(id, ins, window, cx))
    }
    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        ins: Option<&InspectorElementId>,
        caja: Bounds<Pixels>,
        e: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.texto.prepaint(id, ins, caja, e, window, cx);
    }
    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        caja: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let plano = self.texto.layout().clone();
        let t = cx.global::<Tema>();
        let (tinta, marca) = (t.texto, t.acento.opacity(0.3));
        let c = self.editor.read(cx);
        let (sel, foco, vacio, mostrar) = (c.seleccion(), c.foco.clone(), c.texto.is_empty(), c.mostrar);
        let donde = if vacio {
            Some(caja.origin)
        } else {
            plano.position_for_index(c.cursor)
        };
        let alto = plano.line_height();
        if !sel.is_empty() {
            pintar_seleccion(&plano, &sel, marca, window);
        }
        plano.paint_foreground(window, cx).ok();
        if let Some(p) = donde.filter(|_| sel.is_empty() && foco.is_focused(window)) {
            window.paint_quad(fill(Bounds::new(p, size(px(1.5), alto)), tinta));
        }
        let vista = window.content_mask().bounds;
        self.editor.update(cx, |c, cx| {
            *c.plano.borrow_mut() = Some(plano);
            c.mostrar = false;
            if let Some(p) = donde.filter(|_| mostrar) {
                let falta = (p.y + alto - vista.bottom()).max(px(0.)) - (vista.top() - p.y).max(px(0.));
                if falta != px(0.) {
                    let o = c.rollo.offset();
                    c.rollo.set_offset(point(o.x, o.y - falta));
                    cx.notify();
                }
            }
        });
        window.handle_input(&foco, ElementInputHandler::new(caja, self.editor.clone()), cx);
    }
}
