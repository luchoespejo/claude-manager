//! Campo de texto de un renglón. GPUI no trae uno: este cubre lo que usa la app (escribir, seleccionar todo, pegar, moverse).
use std::ops::Range;

use gpui::{
    Bounds, Context, ElementInputHandler, EntityInputHandler, EventEmitter, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent,
    ParentElement, Pixels, Point, Render, SharedString, Styled, TextAlign, TextRun, UTF16Selection, Window, canvas, div, fill, point, px,
    size,
};

use crate::{medida::med, tema::Tema};

const PUNTO: char = '•';

/// Se escribió, borró o pegó algo. `poner` no lo emite: ese cambio lo hace el formulario.
pub struct Cambio;

pub struct Campo {
    pub foco: FocusHandle,
    texto: String,
    guia: SharedString, // se ve mientras está vacío
    cursor: usize,      // en bytes, siempre en el borde de un carácter
    ancla: usize,       // el otro extremo de la selección; igual al cursor cuando no hay
    marcado: Option<Range<usize>>,
    secreto: bool, // no se muestra ni se copia lo escrito
}
impl EventEmitter<Cambio> for Campo {}

impl Campo {
    pub fn new(guia: &'static str, cx: &mut Context<Self>) -> Self {
        Self {
            foco: cx.focus_handle(),
            texto: String::new(),
            guia: guia.into(),
            cursor: 0,
            ancla: 0,
            marcado: None,
            secreto: false,
        }
    }

    /// Para una clave.
    pub fn secreto(self) -> Self {
        Self { secreto: true, ..self }
    }

    pub fn texto(&self) -> &str {
        &self.texto
    }

    pub fn guiar(&mut self, guia: &'static str, cx: &mut Context<Self>) {
        if self.guia != guia {
            self.guia = guia.into();
            cx.notify();
        }
    }

    pub fn poner(&mut self, texto: String, cx: &mut Context<Self>) {
        self.cursor = texto.len();
        self.ancla = self.cursor;
        self.marcado = None;
        self.texto = texto;
        cx.notify();
    }

    pub fn seleccionar_todo(&mut self) {
        (self.ancla, self.cursor) = (0, self.texto.len());
    }

    fn seleccion(&self) -> Range<usize> {
        self.cursor.min(self.ancla)..self.cursor.max(self.ancla)
    }

    fn reemplazar(&mut self, r: Range<usize>, nuevo: &str, cx: &mut Context<Self>) {
        // Un renglón solo: lo pegado con saltos de línea queda en uno.
        let nuevo: String = nuevo.chars().filter(|c| !c.is_control()).collect();
        self.texto.replace_range(r.clone(), &nuevo);
        self.cursor = r.start + nuevo.len();
        self.ancla = self.cursor;
        cx.emit(Cambio);
        cx.notify();
    }

    fn izquierda(&self, palabra: bool) -> usize {
        let antes = &self.texto[..self.cursor];
        if palabra {
            let corte = antes.trim_end_matches(['/', ' ', '-']);
            return corte.rfind(['/', ' ', '-']).map_or(0, |i| i + 1);
        }
        antes.char_indices().next_back().map_or(0, |(i, _)| i)
    }

    fn derecha(&self, palabra: bool) -> usize {
        let resto = &self.texto[self.cursor..];
        let largo = if palabra {
            resto
                .char_indices()
                .skip(1)
                .find(|(_, c)| ['/', ' ', '-'].contains(c))
                .map(|(i, _)| i)
        } else {
            resto.char_indices().nth(1).map(|(i, _)| i)
        };
        self.cursor + largo.unwrap_or(resto.len())
    }

    fn tecla(&mut self, e: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let m = &e.keystroke.modifiers;
        let sel = self.seleccion();
        let mover = match e.keystroke.key.as_str() {
            "left" | "right" if self.texto.is_empty() => None, // vacío no hay por dónde moverse: le sirven al formulario
            "left" if !sel.is_empty() && !m.shift => Some(sel.start),
            "right" if !sel.is_empty() && !m.shift => Some(sel.end),
            "left" => Some(self.izquierda(m.control)),
            "right" => Some(self.derecha(m.control)),
            "home" => Some(0),
            "end" => Some(self.texto.len()),
            _ => None,
        };
        if let Some(a) = mover {
            self.cursor = a;
            if !m.shift {
                self.ancla = a;
            }
        } else {
            match e.keystroke.key.as_str() {
                "backspace" if sel.is_empty() => self.reemplazar(self.izquierda(m.control)..self.cursor, "", cx),
                "delete" if sel.is_empty() => self.reemplazar(self.cursor..self.derecha(m.control), "", cx),
                "backspace" | "delete" => self.reemplazar(sel, "", cx),
                "a" if m.control => self.seleccionar_todo(),
                "c" | "x" if m.control && self.secreto => {}
                "c" | "x" if m.control && !sel.is_empty() => {
                    crate::portapapeles::copiar(self.texto[sel.clone()].to_string(), cx);
                    if e.keystroke.key == "x" {
                        self.reemplazar(sel, "", cx);
                    }
                }
                "v" if m.control => {
                    if let Some(t) = cx.read_from_clipboard().and_then(|i| i.text()) {
                        self.reemplazar(sel, &t, cx);
                    }
                }
                _ => return, // Enter, Tab, Esc y las flechas verticales son del formulario
            }
        }
        cx.stop_propagation();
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

/// El sistema cuenta el texto en unidades UTF-16; acá se cuenta en bytes.
pub fn a16(texto: &str, byte: usize) -> usize {
    texto[..byte].encode_utf16().count()
}

pub fn a8(texto: &str, u16s: usize) -> usize {
    let mut n = 0;
    for (i, c) in texto.char_indices() {
        if n >= u16s {
            return i;
        }
        n += c.len_utf16();
    }
    texto.len()
}

impl EntityInputHandler for Campo {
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
    fn bounds_for_range(&mut self, _: Range<usize>, caja: Bounds<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<Bounds<Pixels>> {
        Some(caja)
    }
    fn character_index_for_point(&mut self, _: Point<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        None
    }
}

impl Render for Campo {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.global::<Tema>();
        let (mut texto, mut sel, mut cursor) = (self.texto.clone(), self.seleccion(), self.cursor);
        if self.secreto {
            let tapado = |hasta: usize| PUNTO.len_utf8() * self.texto[..hasta].chars().count();
            (sel, cursor) = (tapado(sel.start)..tapado(sel.end), tapado(cursor));
            texto = PUNTO.to_string().repeat(self.texto.chars().count());
        }
        let vacio = texto.is_empty();
        let visto = if vacio { self.guia.clone() } else { texto.into() };
        let (tinta, acento, foco, este) = (t.texto, t.acento, self.foco.clone(), cx.entity());
        let color = if vacio { t.apagado } else { tinta };
        let enfocado = self.foco.is_focused(window);
        let lienzo = canvas(
            |_, _, _| (),
            move |caja, _, window, cx| {
                let estilo = window.text_style();
                let run = TextRun {
                    len: visto.len(),
                    font: estilo.font(),
                    color,
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                };
                let tamano = estilo.font_size.to_pixels(window.rem_size());
                let linea = window.text_system().shape_line(visto.clone(), tamano, &[run], None);
                // Una ruta más larga que el campo se corre para que el cursor siempre se vea.
                let corre = (linea.x_for_index(cursor) - caja.size.width + px(2.)).max(px(0.));
                let origen = point(caja.origin.x - corre, caja.origin.y);
                let x = |i| origen.x + linea.x_for_index(i);
                if !sel.is_empty() {
                    let b = Bounds::from_corners(point(x(sel.start), caja.top()), point(x(sel.end), caja.bottom()));
                    window.paint_quad(fill(b, acento.opacity(0.3)));
                } else if enfocado {
                    window.paint_quad(fill(
                        Bounds::new(point(x(cursor), caja.top()), size(px(1.5), caja.size.height)),
                        tinta,
                    ));
                }
                linea.paint(origen, caja.size.height, TextAlign::Left, None, window, cx).ok();
                window.handle_input(&foco, ElementInputHandler::new(caja, este), cx);
            },
        );
        div()
            .track_focus(&self.foco)
            .on_key_down(cx.listener(Self::tecla))
            .flex()
            .items_center()
            .overflow_hidden()
            .cursor_text()
            .child(lienzo.flex_1().h(med(22.)))
    }
}
