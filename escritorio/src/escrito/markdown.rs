//! Lee el Markdown de claude y lo deja en piezas listas para dibujar. Es texto de un agente: el HTML se muestra tal cual, nunca se
//! interpreta, y las imágenes de afuera quedan como enlace, sin bajarlas.
use std::{ops::Range, rc::Rc};

use gpui::SharedString;
use pulldown_cmark::{Alignment, Event, Options, Parser, Tag, TagEnd};

use crate::enlaces::{self, Cosa};

/// Un tramo de texto corrido: es la unidad que se dibuja, se selecciona y se copia.
#[derive(Debug, PartialEq, Default)]
pub struct Hoja {
    pub n: u32, // su lugar dentro del bloque, para ordenar una selección
    pub texto: SharedString,
    pub estilos: Vec<(Range<usize>, Estilo)>, // sin superponerse y en orden
    pub cosas: Vec<(Range<usize>, Cosa)>,     // ídem
    pub antes: SharedString,                  // qué la separa de la anterior al copiar
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Estilo {
    pub negrita: bool,
    pub cursiva: bool,
    pub tachado: bool,
    pub codigo: bool,
}

#[derive(Debug, PartialEq)]
pub enum Nodo {
    Parrafo(Rc<Hoja>),
    Titulo(u8, Rc<Hoja>),
    Codigo(Rc<Hoja>),
    Cita(Vec<Nodo>),
    Lista {
        desde: Option<u64>,
        items: Vec<Item>,
    },
    Tabla {
        columnas: Vec<Alignment>,
        filas: Vec<Vec<Rc<Hoja>>>,
    },
    Raya,
}

#[derive(Debug, PartialEq)]
pub struct Item {
    pub hecho: Option<bool>, // casilla de una lista de tareas
    pub nodos: Vec<Nodo>,
}

impl Hoja {
    /// Texto sin formato. Las URL y las rutas se reconocen igual.
    pub fn llana(n: u32, texto: impl Into<SharedString>, antes: &'static str) -> Rc<Self> {
        let texto = texto.into();
        let cosas = enlaces::todas(&texto);
        Rc::new(Self {
            n,
            texto,
            cosas,
            antes: antes.into(),
            ..Default::default()
        })
    }
}

impl Nodo {
    pub fn hojas<'a>(&'a self, v: &mut Vec<&'a Rc<Hoja>>) {
        match self {
            Nodo::Parrafo(h) | Nodo::Titulo(_, h) | Nodo::Codigo(h) => v.push(h),
            Nodo::Cita(n) => n.iter().for_each(|n| n.hojas(v)),
            Nodo::Lista { items, .. } => items.iter().flat_map(|i| &i.nodos).for_each(|n| n.hojas(v)),
            Nodo::Tabla { filas, .. } => v.extend(filas.iter().flatten()),
            Nodo::Raya => {}
        }
    }
}

pub fn leer(texto: &str) -> Vec<Nodo> {
    let con = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
    let mut l = Lector::default();
    l.abrir();
    Parser::new_ext(texto, con).for_each(|e| l.evento(e));
    l.cerrar_suelto();
    l.pila.pop().unwrap_or_default()
}

/// El lector va guardando la hoja a medio escribir y una pila con lo que hay abierto (citas, ítems).
#[derive(Default)]
struct Lector {
    pila: Vec<Vec<Nodo>>,
    listas: Vec<(Option<u64>, Vec<Item>)>,
    hechos: Vec<Option<bool>>,
    tabla: Vec<Vec<Rc<Hoja>>>,
    columnas: Vec<Alignment>,
    n: u32,
    texto: String,
    estilos: Vec<(Range<usize>, Estilo)>,
    cosas: Vec<(Range<usize>, Cosa)>,
    estilo: Estilo,
    enlace: Option<(usize, String)>,
    antes: Option<String>, // separador pedido por un ítem para su primera hoja
}

impl Lector {
    fn abrir(&mut self) {
        self.pila.push(vec![]);
    }

    fn poner(&mut self, n: Nodo) {
        if let Some(v) = self.pila.last_mut() {
            v.push(n);
        }
    }

    fn sumar(&mut self, t: &str, e: Estilo) {
        let d = self.texto.len();
        self.texto.push_str(t);
        let r = d..self.texto.len();
        if e == Estilo::default() || r.is_empty() {
            return;
        }
        match self.estilos.last_mut() {
            Some((u, x)) if *x == e && u.end == r.start => u.end = r.end,
            _ => self.estilos.push((r, e)),
        }
    }

    fn hoja(&mut self, separa: &'static str) -> Rc<Hoja> {
        self.n += 1;
        let texto = std::mem::take(&mut self.texto);
        let mut cosas = std::mem::take(&mut self.cosas);
        // Una URL suelta no es un enlace para Markdown, pero la persona la quiere abrir igual.
        for (r, c) in enlaces::todas(&texto) {
            if !cosas.iter().any(|(x, _)| x.start < r.end && r.start < x.end) {
                cosas.push((r, c));
            }
        }
        cosas.sort_by_key(|(r, _)| r.start);
        Rc::new(Hoja {
            n: self.n,
            texto: texto.into(),
            estilos: std::mem::take(&mut self.estilos),
            cosas,
            antes: self.antes.take().map_or(separa.into(), Into::into),
        })
    }

    /// En una lista apretada el texto del ítem viene suelto, sin párrafo que lo abra ni lo cierre.
    fn cerrar_suelto(&mut self) {
        if !self.texto.trim().is_empty() {
            let h = self.hoja("\n\n");
            self.poner(Nodo::Parrafo(h));
        }
        self.texto.clear();
        self.estilos.clear();
        self.cosas.clear();
    }

    fn evento(&mut self, e: Event) {
        match e {
            Event::Text(t) => self.sumar(&t, self.estilo),
            Event::Code(t) => {
                let e = Estilo {
                    codigo: true,
                    ..self.estilo
                };
                let d = self.texto.len();
                self.sumar(&t, e);
                // Una carpeta entre comillas de código («docs/plan/»). En texto común una barra al final puede ser cualquier cosa.
                if self.enlace.is_none() && t.len() > 1 && t.ends_with('/') && !t.contains("//") && !t.contains(char::is_whitespace) {
                    let ruta = Cosa::Ruta {
                        ruta: t.to_string(),
                        linea: 0,
                    };
                    self.cosas.push((d..self.texto.len(), ruta));
                }
            }
            Event::Html(t) | Event::InlineHtml(t) => self.sumar(&t, self.estilo),
            Event::SoftBreak => self.sumar(" ", self.estilo),
            Event::HardBreak => self.sumar("\n", self.estilo),
            Event::Rule => self.poner(Nodo::Raya),
            Event::TaskListMarker(si) => {
                if let Some(h) = self.hechos.last_mut() {
                    *h = Some(si);
                }
            }
            Event::Start(t) => self.empieza(t),
            Event::End(t) => self.termina(t),
            _ => {}
        }
    }

    fn empieza(&mut self, t: Tag) {
        match t {
            Tag::Strong => self.estilo.negrita = true,
            Tag::Emphasis => self.estilo.cursiva = true,
            Tag::Strikethrough => self.estilo.tachado = true,
            Tag::Link { dest_url, .. } | Tag::Image { dest_url, .. } if self.enlace.is_none() => {
                self.enlace = Some((self.texto.len(), dest_url.to_string()));
            }
            Tag::Link { .. } | Tag::Image { .. } => {}
            Tag::Paragraph | Tag::Heading { .. } | Tag::HtmlBlock | Tag::CodeBlock(_) | Tag::BlockQuote(_) | Tag::List(_) => {
                self.cerrar_suelto();
                match t {
                    Tag::BlockQuote(_) => self.abrir(),
                    Tag::List(desde) => self.listas.push((desde, vec![])),
                    _ => {}
                }
            }
            Tag::Item => {
                self.abrir();
                self.hechos.push(None);
                // Al copiar, la lista tiene que seguir siendo una lista: con su número y su sangría.
                let sangria = "  ".repeat(self.listas.len().saturating_sub(1));
                let (marca, primero) = match self.listas.last() {
                    Some((Some(d), v)) => (format!("{}. ", d + v.len() as u64), v.is_empty()),
                    Some((None, v)) => ("- ".into(), v.is_empty()),
                    None => (String::new(), false),
                };
                let aire = if primero && self.listas.len() == 1 { "\n\n" } else { "\n" };
                self.antes = Some(format!("{aire}{sangria}{marca}"));
            }
            Tag::Table(c) => {
                self.cerrar_suelto();
                self.columnas = c;
            }
            Tag::TableHead | Tag::TableRow => self.tabla.push(vec![]),
            _ => {}
        }
    }

    fn termina(&mut self, t: TagEnd) {
        match t {
            TagEnd::Strong => self.estilo.negrita = false,
            TagEnd::Emphasis => self.estilo.cursiva = false,
            TagEnd::Strikethrough => self.estilo.tachado = false,
            TagEnd::Link | TagEnd::Image => {
                if let Some((d, destino)) = self.enlace.take()
                    && d < self.texto.len()
                    && let Some(c) = enlaces::de_destino(&destino)
                {
                    self.cosas.push((d..self.texto.len(), c));
                }
            }
            TagEnd::Heading(nivel) => {
                let h = self.hoja("\n\n");
                self.poner(Nodo::Titulo(nivel as u8, h));
            }
            TagEnd::Paragraph | TagEnd::HtmlBlock => self.cerrar_suelto(),
            TagEnd::CodeBlock => {
                self.texto.truncate(self.texto.trim_end_matches('\n').len());
                let h = self.hoja("\n\n");
                self.poner(Nodo::Codigo(h));
            }
            TagEnd::BlockQuote(_) => {
                self.cerrar_suelto();
                let v = self.pila.pop().unwrap_or_default();
                self.poner(Nodo::Cita(v));
            }
            TagEnd::Item => {
                self.cerrar_suelto();
                let (nodos, hecho) = (self.pila.pop().unwrap_or_default(), self.hechos.pop().flatten());
                if let Some((_, items)) = self.listas.last_mut() {
                    items.push(Item { hecho, nodos });
                }
            }
            TagEnd::List(_) => {
                if let Some((desde, items)) = self.listas.pop() {
                    self.poner(Nodo::Lista { desde, items });
                }
            }
            TagEnd::TableCell => {
                let primera = self.tabla.last().is_none_or(|f| f.is_empty());
                let h = self.hoja(if primera { "\n" } else { "\t" });
                if let Some(f) = self.tabla.last_mut() {
                    f.push(h);
                }
            }
            TagEnd::Table => {
                let (columnas, filas) = (std::mem::take(&mut self.columnas), std::mem::take(&mut self.tabla));
                self.poner(Nodo::Tabla { columnas, filas });
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hojas(t: &str) -> Vec<Rc<Hoja>> {
        let nodos = leer(t);
        let mut v = vec![];
        nodos.iter().for_each(|n| n.hojas(&mut v));
        v.into_iter().cloned().collect()
    }

    /// Lo mismo que arma la selección: cada hoja con su separador, menos la primera.
    fn copiado(t: &str) -> String {
        let v = hojas(t);
        assert!(v.windows(2).all(|p| p[0].n < p[1].n), "las hojas tienen que ir en orden");
        let resto = v.iter().skip(1).map(|h| format!("{}{}", h.antes, h.texto));
        v.first().map(|h| h.texto.to_string()).unwrap_or_default() + &resto.collect::<String>()
    }

    #[test]
    fn arma_cada_pieza() {
        let n = leer("# Uno\n\nhola **ya** `a.rs`\n\n```rust\nfn x() {}\n```\n> cita\n\n---\n");
        let [Nodo::Titulo(1, _), Nodo::Parrafo(p), Nodo::Codigo(c), Nodo::Cita(q), Nodo::Raya] = &n[..] else {
            panic!("{n:?}")
        };
        assert_eq!((p.texto.as_ref(), c.texto.as_ref(), q.len()), ("hola ya a.rs", "fn x() {}", 1));
        assert!(p.estilos[0].1.negrita && p.estilos[1].1.codigo);
        assert_eq!(&p.texto[p.estilos[1].0.clone()], "a.rs");
        assert!(matches!(&p.cosas[..], [(_, Cosa::Ruta { ruta, .. })] if ruta == "a.rs"));
    }

    #[test]
    fn listas_anidadas_tareas_y_tablas() {
        let n = leer("3. uno\n   - dentro\n4. dos\n\n- [x] hecha\n- [ ] falta\n\n|a|b|\n|-|-:|\n|1|2|\n");
        let [
            Nodo::Lista { desde: Some(3), items },
            Nodo::Lista {
                desde: None,
                items: tareas,
            },
            Nodo::Tabla { filas, .. },
        ] = &n[..]
        else {
            panic!("{n:?}")
        };
        assert!(matches!(&items[0].nodos[..], [Nodo::Parrafo(_), Nodo::Lista { .. }]));
        assert_eq!(tareas.iter().map(|i| i.hecho).collect::<Vec<_>>(), [Some(true), Some(false)]);
        assert_eq!((filas.len(), filas[1][1].texto.as_ref()), (2, "2"));
    }

    #[test]
    fn al_copiar_se_mantiene_la_forma() {
        assert_eq!(copiado("uno\n\n- a\n- b\n\n|x|y|\n|-|-|\n|1|2|"), "uno\n\n- a\n- b\nx\ty\n1\t2");
        assert_eq!(copiado("uno\n\n3. a\n   - b\n4. c"), "uno\n\n3. a\n  - b\n4. c");
    }

    #[test]
    fn los_enlaces_van_a_su_destino_y_el_html_queda_a_la_vista() {
        let h = &hojas("ver [el plan](docs/plan.md#L12), https://a.com/x. y [mal](javascript:alert) <b>x</b>")[0];
        let c: Vec<_> = h.cosas.iter().map(|(r, c)| (&h.texto[r.clone()], c.clone())).collect();
        let plan = Cosa::Ruta {
            ruta: "docs/plan.md".into(),
            linea: 12,
        };
        assert_eq!(c, [("el plan", plan), ("https://a.com/x", Cosa::Web("https://a.com/x".into()))]);
        assert!(h.texto.contains("<b>x</b>"));
    }

    /// Mientras claude escribe, el texto llega cortado en cualquier lado.
    #[test]
    fn un_texto_a_medias_no_rompe() {
        let t = "# T\n\n- a **b\n  1. `c\n\n|x|y|\n|-|-|\n|ñ|[l](h\n```rs\nfn";
        for i in (0..=t.len()).filter(|i| t.is_char_boundary(*i)) {
            copiado(&t[..i]);
        }
    }
}
