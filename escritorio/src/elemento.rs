//! Dibuja la grilla. Cada fila se parte en tramos del mismo estilo; GPUI reusa lo ya armado, así que redibujar cuesta poco.
use alacritty_terminal::{
    index::Point as Celda,
    term::{
        TermMode,
        cell::{Cell, Flags},
    },
    vte::ansi::CursorShape,
};
use gpui::{
    App, BorderStyle, Bounds, CursorStyle, DispatchPhase, Element, ElementId, Entity, Font, FontStyle, FontWeight, GlobalElementId, Hitbox,
    HitboxBehavior, Hsla, InspectorElementId, LayoutId, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, ScrollEvent,
    ShapedLine, Style, TextRun, UnderlineStyle, Window, fill, outline, point, px, relative, size,
};

use crate::{
    tema::{Tema, hsla},
    terminal::{EntradaTexto, Tam, Terminal},
    tty7::cajas::{self, Ink},
};

const MARGEN: Pixels = px(8.);

pub struct Pantalla(pub Entity<Terminal>);

#[derive(Default)]
pub struct Cuadro {
    fondos: Vec<(Bounds<Pixels>, Hsla)>,
    textos: Vec<Escrito>,
    rayas: Vec<Raya>,
    marcos: Vec<(Vec<Ink>, Hsla)>,
    cursor: Option<Bounds<Pixels>>,
    contorno: Option<(Bounds<Pixels>, Hsla)>, // el cursor cuando la terminal no tiene el foco
    base: Pixels,                             // de arriba de la celda a la línea donde apoyan las letras
    ancho: Pixels,
    caja: Option<Hitbox>,
}

/// Un texto ya armado y dónde va. `por_celda`: cada letra se pone en su columna exacta, sin importar lo que mida.
struct Escrito {
    origen: Point<Pixels>,
    linea: ShapedLine,
    color: Hsla,
    por_celda: bool,
}

/// Subrayado o tachado de una o más celdas.
struct Raya {
    lugar: Bounds<Pixels>,
    color: Hsla,
    ondulada: bool,
    tacha: bool,
}

#[derive(Clone, PartialEq)]
struct Estilo {
    color: Hsla,
    negrita: bool,
    italica: bool,
    subraya: Option<(Hsla, bool)>,
    tacha: bool,
}

impl Estilo {
    fn tramo(&self, largo: usize, base: &Font) -> TextRun {
        TextRun {
            len: largo,
            font: Font {
                weight: if self.negrita { FontWeight::BOLD } else { base.weight },
                style: if self.italica { FontStyle::Italic } else { base.style },
                ..base.clone()
            },
            color: self.color,
            background_color: None,
            // Las rayas se dibujan aparte, por celda: las de GPUI miden lo que mide el texto y quedan cortas.
            underline: None,
            strikethrough: None,
        }
    }
}

/// Lo que se está juntando de una fila: letras de una celda, seguidas y del mismo estilo.
struct Tramo {
    texto: String,
    desde: usize,
    hasta: usize,
    estilo: Estilo,
}

struct Pluma<'a> {
    origen: Point<Pixels>,
    celda: gpui::Size<Pixels>,
    fuente: &'a Font,
    tamano: Pixels,
}

impl Pluma<'_> {
    fn lugar(&self, col: usize, fila: usize, ancho: usize) -> Bounds<Pixels> {
        Bounds::new(
            self.origen + point(self.celda.width * col as f32, self.celda.height * fila as f32),
            size(self.celda.width * ancho as f32, self.celda.height),
        )
    }

    /// Un tramo de letras latinas, una por celda.
    fn escribir(&self, t: Tramo, fila: usize, c: &mut Cuadro, window: &Window) {
        self.rayar(&t.estilo, self.lugar(t.desde, fila, t.hasta - t.desde), c);
        let run = t.estilo.tramo(t.texto.len(), self.fuente);
        let linea = window.text_system().shape_line(t.texto.into(), self.tamano, &[run], None);
        c.textos.push(Escrito {
            origen: self.lugar(t.desde, fila, 1).origin,
            linea,
            color: t.estilo.color,
            por_celda: true,
        });
    }

    /// Un símbolo que puede venir de otra fuente. Si es más ancho que su lugar, se achica en vez de pisar al de al lado.
    fn escribir_suelto(&self, texto: String, estilo: &Estilo, lugar: Bounds<Pixels>, c: &mut Cuadro, window: &Window) {
        self.rayar(estilo, lugar, c);
        let run = estilo.tramo(texto.len(), self.fuente);
        let texto = gpui::SharedString::from(texto);
        let ts = window.text_system();
        let mut linea = ts.shape_line(texto.clone(), self.tamano, std::slice::from_ref(&run), None);
        if linea.width > lugar.size.width * 1.1 {
            linea = ts.shape_line(texto, self.tamano * (lugar.size.width / linea.width), &[run], None);
        }
        c.textos.push(Escrito {
            origen: lugar.origin,
            linea,
            color: estilo.color,
            por_celda: false,
        });
    }

    /// Lo que se está componiendo (un acento, un ideograma), todavía sin mandar.
    fn componer(&self, texto: &str, origen: Point<Pixels>, tema: &Tema, c: &mut Cuadro, window: &Window) {
        let e = Estilo {
            color: hsla(tema.term_texto),
            negrita: false,
            italica: false,
            subraya: Some((tema.acento, false)),
            tacha: false,
        };
        let largo = Bounds::new(origen, size(self.celda.width * texto.chars().count() as f32, self.celda.height));
        self.escribir_suelto(texto.to_string(), &e, largo, c, window);
    }

    fn rayar(&self, e: &Estilo, lugar: Bounds<Pixels>, c: &mut Cuadro) {
        if let Some((color, ondulada)) = e.subraya {
            c.rayas.push(Raya {
                lugar,
                color,
                ondulada,
                tacha: false,
            });
        }
        if e.tacha {
            c.rayas.push(Raya {
                lugar,
                color: e.color,
                ondulada: false,
                tacha: true,
            });
        }
    }
}

/// Cuánto mide una celda, dónde empieza la grilla y cuántas entran.
struct Medidas {
    celda: gpui::Size<Pixels>,
    base: Pixels, // de arriba de la celda a la línea donde apoyan las letras
    origen: Point<Pixels>,
    tam: Tam,
}

impl Medidas {
    fn new(caja: Bounds<Pixels>, fuente: &Font, tamano: Pixels, window: &Window) -> Self {
        // La celda se redondea a píxeles de la pantalla: si no, cada columna cae en una fracción distinta y el texto baila.
        let ts = window.text_system().clone();
        let id = ts.resolve_font(fuente);
        let escala = window.scale_factor();
        let justo = |p: Pixels| px((p.as_f32() * escala).round().max(1.) / escala);
        let ancho = justo(ts.advance(id, tamano, 'm').map(|a| a.width).unwrap_or(tamano * 0.6));
        let alto = justo((ts.ascent(id, tamano) + ts.descent(id, tamano).abs()).max(tamano * 1.2));
        let celda = size(ancho, alto);
        let (asc, desc) = (ts.ascent(id, tamano), ts.descent(id, tamano).abs());
        let base = justo((alto - asc - desc) / 2. + asc);
        let origen = point(justo(caja.origin.x + MARGEN), justo(caja.origin.y + MARGEN));
        let cols = ((caja.size.width - MARGEN * 2.) / ancho).max(0.) as usize;
        let filas = ((caja.size.height - MARGEN * 2.) / alto).max(0.) as usize;
        Self {
            celda,
            base,
            origen,
            tam: Tam { cols, filas },
        }
    }
}

impl Cuadro {
    /// Las celdas seguidas del mismo color van en un solo rectángulo.
    fn pintar_fondo(&mut self, lugar: Bounds<Pixels>, k: Hsla) {
        match self.fondos.last_mut() {
            Some((b, u)) if *u == k && b.origin.y == lugar.origin.y && b.right() == lugar.origin.x => b.size.width += lugar.size.width,
            _ => self.fondos.push((lugar, k)),
        }
    }

    fn pintar_cursor(&mut self, b: Bounds<Pixels>, forma: CursorShape, color: Hsla, con_foco: bool) {
        let fino = px(2.);
        match forma {
            CursorShape::Block if con_foco => {}
            CursorShape::Beam if con_foco => self.fondos.push((Bounds::new(b.origin, size(fino, b.size.height)), color)),
            CursorShape::Underline if con_foco => self
                .fondos
                .push((Bounds::new(point(b.left(), b.bottom() - fino), size(b.size.width, fino)), color)),
            // Sin foco, solo el contorno: se ve dónde está pero no parece que se pueda escribir ahí.
            _ => self.contorno = Some((b, color)),
        }
    }
}

fn forma_cursor(pedida: CursorShape, ajuste: &str) -> CursorShape {
    // «Bloque» es también lo que hay cuando el programa no pidió nada: ahí vale el ajuste de la persona.
    match (pedida, ajuste) {
        (CursorShape::Block, "bar") => CursorShape::Beam,
        (CursorShape::Block, "underline") => CursorShape::Underline,
        (f, _) => f,
    }
}

impl Escrito {
    fn pintar(&self, c: &Cuadro, window: &mut Window) {
        let arriba = self.origen.y + c.base;
        let texto = &self.linea.text;
        for run in &self.linea.runs {
            for g in run.glyphs.iter() {
                let x = if self.por_celda {
                    let col = if texto.is_ascii() {
                        g.index
                    } else {
                        texto[..g.index].chars().count()
                    };
                    c.ancho * col as f32
                } else {
                    g.position.x
                };
                let donde = point(self.origen.x + x, arriba + g.position.y);
                let r = if g.is_emoji {
                    window.paint_emoji(donde, run.font_id, g.id, self.linea.font_size)
                } else {
                    window.paint_glyph(donde, run.font_id, g.id, self.linea.font_size, self.color)
                };
                r.ok(); // una letra que no se pudo dibujar no puede frenar el resto de la pantalla
            }
        }
    }
}

fn mezcla(a: Hsla, b: Hsla, cuanto: f32) -> Hsla {
    b.blend(a.opacity(cuanto))
}

impl Element for Pantalla {
    type RequestLayoutState = ();
    type PrepaintState = Cuadro;

    fn id(&self) -> Option<ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let mut s = Style::default();
        s.size.width = relative(1.).into();
        s.size.height = relative(1.).into();
        (window.request_layout(s, [], cx), ())
    }

    #[expect(clippy::too_many_lines, reason = "es un solo recorrido de las celdas, y se hace en cada cuadro")]
    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        caja: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Cuadro {
        let mut c = Cuadro {
            caja: Some(window.insert_hitbox(caja, HitboxBehavior::Normal)),
            ..Default::default()
        };
        let tema = cx.global::<Tema>();
        let (fuente, tamano) = (tema.fuente.clone(), tema.tamano);

        let m = Medidas::new(caja, &fuente, tamano, window);
        let Medidas { celda, origen, tam, .. } = m;
        let escala = window.scale_factor();
        (c.ancho, c.base) = (celda.width, m.base);
        self.0.update(cx, |t, cx| {
            t.celda = celda;
            t.geo = Bounds::new(origen, size(celda.width * tam.cols as f32, celda.height * tam.filas as f32));
            t.ajustar(tam, cx);
        });

        let con_foco = self.0.read(cx).foco.is_focused(window) && window.is_window_active();
        let parpadea = con_foco && cx.global::<Tema>().parpadea;
        let se_ve = self.0.update(cx, |t, cx| t.latir(parpadea, cx));
        let vista = self.0.read(cx);
        let tema = cx.global::<Tema>();
        let pluma = Pluma {
            origen,
            celda,
            fuente: &fuente,
            tamano,
        };
        let contenido = vista.term.renderable_content();
        let propios = contenido.colors;
        let corrido = contenido.display_offset as i32;
        let fondo_base = tema.term_fondo;

        // --- cursor
        let mut bloque = None;
        let cur = contenido.cursor;
        let fila_cursor = cur.point.line.0 + corrido;
        if contenido.mode.contains(TermMode::SHOW_CURSOR) && fila_cursor >= 0 && cur.shape != CursorShape::Hidden {
            let b = pluma.lugar(cur.point.column.0, fila_cursor as usize, 1);
            c.cursor = Some(b);
            let forma = forma_cursor(cur.shape, &tema.cursor);
            let color = hsla(tema.indice(alacritty_terminal::vte::ansi::NamedColor::Cursor as usize, propios));
            // `c.cursor` queda puesto igual: dice dónde va lo que se está componiendo.
            bloque = se_ve.then_some((cur.point, b, forma, color));
        }

        // --- celdas
        let mut fila_actual = i32::MIN;
        let mut tramo: Option<Tramo> = None;
        for it in contenido.display_iter {
            let (p, cel): (Celda, &Cell) = (it.point, it.cell);
            let fila = p.line.0 + corrido;
            if fila != fila_actual {
                if let Some(t) = tramo.take() {
                    pluma.escribir(t, fila_actual as usize, &mut c, window);
                }
                fila_actual = fila;
            }
            if cel.flags.intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER) {
                continue;
            }
            let (col, f) = (p.column.0, fila as usize);
            let doble = cel.flags.contains(Flags::WIDE_CHAR);
            let lugar = pluma.lugar(col, f, if doble { 2 } else { 1 });

            let negrita = cel.flags.contains(Flags::BOLD);
            let mut texto = tema.resolver(cel.fg, negrita, propios);
            let mut fondo = tema.resolver(cel.bg, false, propios);
            if cel.flags.contains(Flags::INVERSE) {
                std::mem::swap(&mut texto, &mut fondo);
            }
            let mut color = hsla(texto);
            let mut pinta = (fondo != fondo_base).then(|| hsla(fondo));
            if cel.flags.contains(Flags::DIM) {
                color = mezcla(color, hsla(fondo), 0.5);
            }
            if contenido.selection.is_some_and(|s| s.contains(p)) {
                pinta = Some(tema.term_seleccion);
            }
            if let Some((donde, _, CursorShape::Block, cc)) = &bloque
                && *donde == p
                && con_foco
            {
                pinta = Some(*cc);
                color = hsla(fondo_base);
            }
            if let Some(k) = pinta {
                c.pintar_fondo(lugar, k);
            }

            let bajo_mouse = vista.enlace.as_ref().is_some_and(|e| e.desde <= p && p <= e.hasta);
            let subraya = (cel.flags.intersects(Flags::ALL_UNDERLINES) || bajo_mouse).then(|| {
                let k = cel
                    .underline_color()
                    .map(|k| hsla(tema.resolver(k, false, propios)))
                    .unwrap_or(color);
                (k, cel.flags.contains(Flags::UNDERCURL))
            });
            let estilo = Estilo {
                color,
                negrita,
                italica: cel.flags.contains(Flags::ITALIC),
                subraya,
                tacha: cel.flags.contains(Flags::STRIKEOUT),
            };
            let ch = if cel.flags.contains(Flags::HIDDEN) || cel.c == '\t' || cel.c.is_control() {
                ' '
            } else {
                cel.c
            };
            if ch == ' ' && estilo.subraya.is_none() && !estilo.tacha && cel.zerowidth().is_none() {
                // Un espacio suelto sigue el tramo (no se ve, así que el color da igual); varios seguidos lo cortan.
                match &mut tramo {
                    Some(t) if t.hasta == col && !t.texto.ends_with(' ') && t.estilo.subraya.is_none() && !t.estilo.tacha => {
                        t.texto.push(' ');
                        t.hasta += 1;
                    }
                    _ => {
                        if let Some(t) = tramo.take() {
                            pluma.escribir(t, f, &mut c, window);
                        }
                    }
                }
                continue;
            }
            // Las letras latinas van juntas. Lo demás (íconos, CJK, emojis, símbolos) puede salir de otra fuente con otro ancho:
            // va suelto en su celda, así no corre a los de al lado.
            if !doble && ch < '\u{250}' && cel.zerowidth().is_none() {
                match &mut tramo {
                    Some(t) if t.hasta == col && t.estilo == estilo => {
                        t.texto.push(ch);
                        t.hasta += 1;
                    }
                    _ => {
                        if let Some(t) = tramo.replace(Tramo {
                            texto: ch.into(),
                            desde: col,
                            hasta: col + 1,
                            estilo,
                        }) {
                            pluma.escribir(t, f, &mut c, window);
                        }
                    }
                }
                continue;
            }
            if let Some(t) = tramo.take() {
                pluma.escribir(t, f, &mut c, window);
            }
            if let Some(tinta) = cajas::glyph(ch, lugar, escala) {
                c.marcos.push((tinta, estilo.color));
                continue;
            }
            let mut s = String::from(ch);
            s.extend(cel.zerowidth().into_iter().flatten());
            pluma.escribir_suelto(s, &estilo, lugar, &mut c, window);
        }
        if let Some(t) = tramo.take() {
            pluma.escribir(t, fila_actual as usize, &mut c, window);
        }

        if let Some((_, b, forma, color)) = bloque {
            c.pintar_cursor(b, forma, color, con_foco);
        }
        if !vista.marcado.is_empty()
            && let Some(b) = c.cursor
        {
            pluma.componer(&vista.marcado, b.origin, tema, &mut c, window);
        }
        c
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        caja: Bounds<Pixels>,
        _: &mut (),
        c: &mut Cuadro,
        window: &mut Window,
        cx: &mut App,
    ) {
        let hitbox = c.caja.take().expect("la arma prepaint");
        window.paint_quad(fill(caja, hsla(cx.global::<Tema>().term_fondo)));
        for (b, k) in c.fondos.drain(..) {
            window.paint_quad(fill(b, k));
        }
        for (tinta, k) in c.marcos.drain(..) {
            for t in tinta {
                match t {
                    Ink::Rect(b) => window.paint_quad(fill(b, k)),
                    Ink::Shade(b, a) => window.paint_quad(fill(b, k.opacity(a))),
                    Ink::Path(p) => window.paint_path(p, k),
                }
            }
        }
        if let Some((b, k)) = c.contorno.take() {
            window.paint_quad(outline(b, k, BorderStyle::Solid));
        }
        for t in &c.textos {
            t.pintar(c, window);
        }
        for r in &c.rayas {
            let y = if r.tacha { c.base * 0.68 } else { c.base + px(2.) };
            let trazo = UnderlineStyle {
                thickness: px(1.),
                color: Some(r.color),
                wavy: r.ondulada,
            };
            window.paint_underline(r.lugar.origin + point(px(0.), y), r.lugar.size.width, &trazo);
        }

        let vista = &self.0;
        if vista.read(cx).enlace.is_some() {
            window.set_cursor_style(CursorStyle::PointingHand, &hitbox);
        } else if !vista.read(cx).term.mode().intersects(TermMode::MOUSE_MODE) {
            window.set_cursor_style(CursorStyle::IBeam, &hitbox);
        }
        let foco = vista.read(cx).foco.clone();
        let cursor = c.cursor.unwrap_or(Bounds::new(caja.origin, vista.read(cx).celda));
        window.handle_input(
            &foco,
            EntradaTexto {
                vista: vista.clone(),
                cursor,
            },
            cx,
        );

        window.on_mouse_event({
            let (v, h) = (vista.clone(), hitbox.clone());
            move |e: &MouseDownEvent, fase, window, cx| {
                if fase == DispatchPhase::Bubble && h.is_hovered(window) {
                    window.focus(&foco, cx);
                    v.update(cx, |t, cx| t.aprieta(e.button, e.position, e.click_count, &e.modifiers, cx));
                }
            }
        });
        window.on_mouse_event({
            let (v, h) = (vista.clone(), hitbox.clone());
            move |e: &MouseMoveEvent, fase, window, cx| {
                if fase == DispatchPhase::Bubble {
                    let encima = h.is_hovered(window);
                    v.update(cx, |t, cx| t.mueve(e.position, &e.modifiers, encima, cx));
                }
            }
        });
        window.on_mouse_event({
            let v = vista.clone();
            move |e: &MouseUpEvent, fase, _, cx| {
                if fase == DispatchPhase::Bubble {
                    v.update(cx, |t, cx| t.suelta(e.position, e.click_count, &e.modifiers, cx));
                }
            }
        });
        window.on_mouse_event({
            let v = vista.clone();
            move |e: &ScrollEvent, fase, window, cx| {
                if fase == DispatchPhase::Bubble && hitbox.is_hovered(window) {
                    v.update(cx, |t, cx| t.rueda(e, cx));
                }
            }
        });
    }
}
