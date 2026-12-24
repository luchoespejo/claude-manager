//! El visor: un archivo, un diff o un commit entero, al frente o en el panel de la derecha. Solo muestra; lo que haya que abrir se lo
//! pide a la ventana.
mod renglones;

use std::sync::Arc;

use gpui::{
    AnyElement, Context, Entity, EventEmitter, FocusHandle, Image, ImageFormat, ImageSource, InteractiveElement, IntoElement, KeyDownEvent,
    ListAlignment, ListOffset, ListState, MouseButton, MouseDownEvent, ObjectFit, ParentElement, Pixels, Point, Render, SharedString,
    StatefulInteractiveElement, Styled, StyledImage, Task, Window, div, img, list, prelude::FluentBuilder, px, relative,
};

use serde::Deserialize;

use self::renglones::{Contenido, Renglon, Tono};
pub use self::renglones::{Tipo, tipo};
use crate::{
    api::Servidor,
    chat::Lectura,
    derecho::Pedir,
    enlaces::Cosa,
    escrito::{
        Cual, Leible, Pluma, Seleccion, letra_chica,
        markdown::{Hoja, Nodo},
        oido,
        texto::Clave,
    },
    medida::med,
    piezas,
    tema::Tema,
    terminal::Toque,
    ventana::{cartel, corta, icono},
};
use std::rc::Rc;

const CORTE: usize = 300_000; // el servidor manda hasta acá de un archivo de texto

/// Qué se muestra.
#[derive(Clone, PartialEq, Debug)]
pub enum Fuente {
    Archivo {
        sesion: String,
        ruta: String,
        linea: u32,
    }, // ruta entera
    /// `modo` es el de /git/diff: staged, untracked, commitfile o vacío. La ruta sale de la raíz del repo.
    Diff {
        sesion: String,
        raiz: String,
        ruta: String,
        modo: &'static str,
        hash: String,
    },
    Commit {
        sesion: String,
        hash: String,
        asunto: String,
    },
    /// Un pull request: su descripción y abajo el diff. `ruta` es la del servidor que trae las dos cosas.
    Pr {
        ruta: String,
        titulo: String,
        url: String,
        sesion: String, // vacía si no se llegó desde una
    },
    /// Texto sin formato que ya se tiene: no se pide nada.
    Suelto {
        texto: String,
        sesion: String, // desde dónde se buscan las rutas que nombra; puede no haber
    },
}

/// Lo que contesta el servidor de un pull request.
#[derive(Default, Deserialize)]
#[serde(default)]
struct DetallePr {
    pr: CuerpoPr,
    diff: String,
    #[serde(rename = "diffError")]
    diff_error: String,
}
#[derive(Default, Deserialize)]
#[serde(default)]
struct CuerpoPr {
    body: String,
}

impl Fuente {
    fn titulo(&self) -> String {
        let corto = |h: &str| h.chars().take(10).collect::<String>();
        match self {
            Fuente::Archivo { ruta, .. } => corta(ruta),
            Fuente::Diff { ruta, hash, .. } if !hash.is_empty() => format!("{ruta} · {}", corto(hash)),
            Fuente::Diff { ruta, .. } => ruta.clone(),
            Fuente::Commit { hash, asunto, .. } => format!("{} · {asunto}", corto(hash)),
            Fuente::Pr { titulo, .. } => titulo.clone(),
            Fuente::Suelto { .. } => String::new(),
        }
    }

    pub fn sesion(&self) -> &str {
        match self {
            Fuente::Archivo { sesion, .. }
            | Fuente::Diff { sesion, .. }
            | Fuente::Commit { sesion, .. }
            | Fuente::Pr { sesion, .. }
            | Fuente::Suelto { sesion, .. } => sesion,
        }
    }

    /// El archivo del disco, si hay uno.
    pub fn ruta(&self) -> Option<String> {
        match self {
            Fuente::Archivo { ruta, .. } => Some(ruta.clone()),
            Fuente::Diff { raiz, ruta, .. } => Some(format!("{}/{ruta}", raiz.trim_end_matches('/'))),
            _ => None,
        }
    }

    fn url(&self) -> Option<String> {
        match self {
            Fuente::Pr { url, .. } => Some(url.clone()),
            _ => None,
        }
    }
}

pub enum Suceso {
    Toque(Toque),
    AbrirEn(&'static str, String),
    Cerrar,
}

impl Suceso {
    /// Lo que tiene que hacer la ventana, cuando el visor está adentro de otra pantalla. Cerrarlo es cosa de esa pantalla.
    pub fn pedido(&self, x: &Entity<Visor>) -> Option<Pedir> {
        match self {
            Suceso::Toque(t) => {
                let (x, t) = (x.clone(), t.clone());
                Some(Pedir::new(move |v, window, cx| v.toque_visor(&x, &t, window, cx)))
            }
            Suceso::AbrirEn(como, que) => {
                let (como, que) = (*como, que.clone());
                Some(Pedir::new(move |v, _, cx| v.abrir_en(como, &que, cx)))
            }
            Suceso::Cerrar => None,
        }
    }
}

/// Lo que llega del servidor, antes de leerlo.
enum Traido {
    Texto(String, bool), // y si vino cortado
    Imagen(ImageFormat, Vec<u8>),
    Pr(DetallePr),
}

enum Estado {
    Cargando,
    Falla(SharedString),
    Texto(Contenido),
    Imagen(Arc<Image>),
}

pub struct Visor {
    serv: Servidor,
    pub fuente: Fuente,
    pub foco: FocusHandle,
    al_frente: bool,
    con_cabeza: bool, // adentro de otra pantalla, el título y las acciones los pone ella
    estado: Estado,
    crudo: SharedString, // para copiarlo entero
    cortado: bool,
    lista: ListState,
    marca: Seleccion,
    carga: Option<Task<()>>,
}
impl EventEmitter<Suceso> for Visor {}

pub fn formato(ruta: &str) -> Option<ImageFormat> {
    match ruta.rsplit_once('.')?.1.to_lowercase().as_str() {
        "png" => Some(ImageFormat::Png),
        "jpg" | "jpeg" => Some(ImageFormat::Jpeg),
        "gif" => Some(ImageFormat::Gif),
        "webp" => Some(ImageFormat::Webp),
        "bmp" => Some(ImageFormat::Bmp),
        "svg" => Some(ImageFormat::Svg),
        "ico" => Some(ImageFormat::Ico),
        _ => None,
    }
}

/// Bloquea.
fn traer(s: &Servidor, f: &Fuente) -> anyhow::Result<Traido> {
    let texto = |b: Vec<u8>, tope: usize| {
        let cortado = b.len() >= tope;
        // El corte del servidor puede caer en el medio de una letra.
        Traido::Texto(String::from_utf8_lossy(&b).into_owned(), cortado)
    };
    match f {
        Fuente::Archivo { sesion, ruta, .. } => {
            let q = [("session", sesion.as_str()), ("path", ruta.as_str())];
            match formato(ruta) {
                Some(f) => Ok(Traido::Imagen(f, s.bajar("/api/raw", &q)?)),
                None => Ok(texto(s.bajar("/api/read", &q)?, CORTE)),
            }
        }
        Fuente::Diff {
            sesion, ruta, modo, hash, ..
        } => {
            let q = [("path", ruta.as_str()), ("mode", modo), ("hash", hash.as_str())];
            // Un diff cortado ya trae escrito que está cortado.
            Ok(texto(s.bajar(&format!("/api/sessions/{sesion}/git/diff"), &q)?, usize::MAX))
        }
        Fuente::Commit { sesion, hash, .. } => {
            let q = [("mode", "commit"), ("hash", hash.as_str())];
            Ok(texto(s.bajar(&format!("/api/sessions/{sesion}/git/diff"), &q)?, usize::MAX))
        }
        Fuente::Pr { ruta, .. } => Ok(Traido::Pr(s.leer(ruta)?)),
        Fuente::Suelto { texto, .. } => Ok(Traido::Texto(texto.clone(), false)),
    }
}

impl Visor {
    pub fn new(serv: Servidor, fuente: Fuente, al_frente: bool, cx: &mut Context<Self>) -> Self {
        cx.observe_global::<Tema>(|v, _| v.lista.remeasure()).detach(); // con otro zoom cambian los altos
        cx.observe_global::<Lectura>(|v: &mut Self, cx| {
            v.lista.remeasure();
            cx.notify();
        })
        .detach();
        let mut v = Self {
            serv,
            fuente,
            foco: cx.focus_handle(),
            al_frente,
            con_cabeza: true,
            estado: Estado::Cargando,
            crudo: SharedString::default(),
            cortado: false,
            lista: ListState::new(0, ListAlignment::Top, px(300.)),
            marca: Seleccion::default(),
            carga: None,
        };
        v.cargar(cx);
        v
    }

    pub fn sin_cabeza(self) -> Self {
        Self { con_cabeza: false, ..self }
    }

    pub fn cargar(&mut self, cx: &mut Context<Self>) {
        let (s, f) = (self.serv.clone(), self.fuente.clone());
        let t = cx.background_executor().spawn(async move { traer(&s, &f) });
        self.carga = Some(cx.spawn(async move |this, cx| {
            let r = t.await;
            this.update(cx, |v, cx| {
                v.poner(r);
                cx.notify();
            })
            .ok();
        }));
    }

    fn poner(&mut self, r: anyhow::Result<Traido>) {
        let primera = matches!(self.estado, Estado::Cargando);
        let arriba = self.lista.logical_scroll_top();
        self.estado = match r {
            Err(e) => Estado::Falla(format!("{e:#}").into()),
            Ok(Traido::Imagen(f, b)) => Estado::Imagen(Arc::new(Image::from_bytes(f, b))),
            Ok(Traido::Texto(t, cortado)) => {
                self.cortado = cortado;
                self.crudo = t.into();
                let c = match &self.fuente {
                    Fuente::Archivo { ruta, .. } if tipo(ruta) == Tipo::Markdown => renglones::markdown(&self.crudo),
                    Fuente::Suelto { .. } => renglones::parrafos(&self.crudo),
                    Fuente::Archivo { .. } => renglones::texto(&self.crudo),
                    _ => renglones::diff(&self.crudo),
                };
                Estado::Texto(c)
            }
            Ok(Traido::Pr(d)) => {
                let cuerpo = match d.pr.body.trim() {
                    "" => tr!("*Sin descripción.*"),
                    b => b,
                };
                let sin_diff = match (d.diff.trim().is_empty(), d.diff_error.is_empty()) {
                    (_, false) => trf!(
                        "\n\n---\n\nNo se pudo traer el diff: {}",
                        "\n\n---\n\nCouldn't fetch the diff: {}",
                        d.diff_error
                    ),
                    (true, _) => tr!("\n\n---\n\n*Sin diferencias de texto.*").into(),
                    _ => String::new(),
                };
                let c = renglones::mezcla(&format!("{cuerpo}{sin_diff}"), &d.diff);
                self.crudo = format!("{}\n\n{}", d.pr.body, d.diff).into();
                Estado::Texto(c)
            }
        };
        self.marca.limpiar();
        self.lista.reset(self.cuantas());
        // Al actualizar se sigue leyendo donde se estaba; la primera vez se va al renglón pedido.
        let linea = match &self.fuente {
            Fuente::Archivo { linea, .. } => *linea as usize,
            _ => 0,
        };
        if !primera {
            self.lista.scroll_to(arriba);
        } else if linea > 3 && matches!(&self.estado, Estado::Texto(Contenido::Renglones { .. })) {
            self.lista.scroll_to(ListOffset {
                item_ix: linea - 4, // con unos renglones de contexto arriba
                offset_in_item: px(0.),
            });
        }
    }

    fn cuantas(&self) -> usize {
        match &self.estado {
            Estado::Texto(Contenido::Renglones { filas, .. }) => filas.len(),
            Estado::Texto(Contenido::Markdown(n)) => n.len(),
            Estado::Texto(Contenido::Mezcla { nodos, filas }) => nodos.len() + filas.len(),
            _ => 0,
        }
    }

    /// Los enlaces relativos de un documento salen de su carpeta.
    fn pistas(&self) -> Vec<String> {
        let ruta = self.fuente.ruta();
        ruta.and_then(|r| Some(format!("{}/", r.rsplit_once('/')?.0))).into_iter().collect()
    }

    fn bloques(&self, solo_marcados: bool) -> Vec<(Cual, Vec<Rc<Hoja>>)> {
        let entra = |c: &Cual| !solo_marcados || self.marca.toca(*c);
        let cuales = (0..self.cuantas() as u32).map(|i| (1, i)).filter(entra);
        let del_nodo = |n: &Nodo| {
            let mut v = vec![];
            n.hojas(&mut v);
            v.into_iter().cloned().collect()
        };
        match &self.estado {
            Estado::Texto(Contenido::Mezcla { nodos, filas }) => cuales
                .map(|c| {
                    let i = c.1 as usize;
                    let hojas = nodos.get(i).map_or_else(|| vec![hoja(&filas[i - nodos.len()])], del_nodo);
                    (c, hojas)
                })
                .collect(),
            Estado::Texto(Contenido::Renglones { filas, .. }) => cuales.map(|c| (c, vec![hoja(&filas[c.1 as usize])])).collect(),
            Estado::Texto(Contenido::Markdown(nodos)) => cuales.map(|c| (c, del_nodo(&nodos[c.1 as usize]))).collect(),
            _ => vec![],
        }
    }

    pub fn hay_seleccion(&self) -> bool {
        self.marca.hay()
    }

    pub fn copiar(&self, cx: &mut Context<Self>) {
        let entre = match self.estado {
            Estado::Texto(Contenido::Markdown(_)) => "\n\n",
            _ => "\n",
        };
        let t = self.marca.copia(&self.bloques(true), entre);
        if !t.is_empty() {
            crate::portapapeles::copiar(t, cx);
        }
    }

    pub fn seleccionar_todo(&mut self, cx: &mut Context<Self>) {
        let b = self.bloques(false);
        self.marca.todo(&b);
        cx.notify();
    }

    fn tecla(&mut self, e: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let (k, m) = (e.keystroke.key.as_str(), &e.keystroke.modifiers);
        let pagina = self.lista.viewport_bounds().size.height * 0.9;
        match k {
            "escape" if self.marca.hay() => self.marca.limpiar(),
            "escape" if self.al_frente => cx.emit(Suceso::Cerrar),
            "c" if m.control => self.copiar(cx),
            "a" if m.control => self.seleccionar_todo(cx),
            "pageup" => self.correr(-pagina),
            "pagedown" | "space" => self.correr(pagina),
            "up" => self.correr(px(-60.)),
            "down" => self.correr(px(60.)),
            "home" => self.lista.scroll_to(ListOffset::default()),
            "end" => self.lista.scroll_to_end(),
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    fn fila(&mut self, i: usize, cx: &mut Context<Self>) -> AnyElement {
        let Estado::Texto(x) = &self.estado else {
            return div().into_any_element();
        };
        let t = cx.global::<Tema>();
        let letra = cx.global::<Lectura>().letra;
        let pluma = Pluma { marca: &self.marca, letra };
        let c = (1, i as u32);
        let nodo = |n: &Nodo| {
            // Al frente hay mucho ancho: un renglón que lo ocupe todo no se lee.
            let ancho = if self.al_frente { med(820.) } else { med(10_000.) };
            let n = pluma.nodos(c, std::slice::from_ref(n), cx);
            div()
                .w_full()
                .child(div().mx_auto().max_w(ancho).px_5().py(med(6.)).child(n))
                .into_any_element()
        };
        let renglon = |f: &Renglon, cuantas: Option<usize>| {
            let (fondo, tinta) = match f.tono {
                Tono::Normal => (None, t.texto),
                Tono::Mas => (Some(t.bien.opacity(0.12)), t.texto),
                Tono::Menos => (Some(t.mal.opacity(0.12)), t.texto),
                Tono::Tramo => (None, t.acento),
                Tono::Cabecera => (None, t.apagado),
            };
            let pedida = matches!(&self.fuente, Fuente::Archivo { linea, .. } if *linea as usize == i + 1);
            div()
                .w_full()
                .flex()
                .px_3()
                .font_family(t.fuente.family.clone())
                .text_size(letra_chica(letra))
                .line_height(relative(1.5))
                .text_color(tinta)
                .when_some(fondo, |d, f| d.bg(f))
                .when(pedida, |d| d.bg(t.elegido))
                .when_some(cuantas, |d, cuantas| {
                    let cifras = cuantas.to_string().len() as f32;
                    let n = div()
                        .flex_none()
                        .whitespace_nowrap()
                        .text_right()
                        .w(letra_chica(letra) * (cifras * 0.62) + med(2.))
                        .mr_3();
                    d.child(n.text_color(t.tenue).child((i + 1).to_string()))
                })
                .child(div().flex_1().min_w_0().child(pluma.hoja(c, &hoja(f), t)))
                .into_any_element()
        };
        let dibujo = match x {
            Contenido::Markdown(nodos) => nodos.get(i).map(nodo),
            Contenido::Renglones { filas, numerados } => filas.get(i).map(|f| renglon(f, numerados.then_some(filas.len()))),
            Contenido::Mezcla { nodos, filas } => match i.checked_sub(nodos.len()) {
                None => nodos.get(i).map(nodo),
                Some(0) => filas.first().map(|f| {
                    // El diff empieza después de una línea: es otra cosa que la descripción.
                    // El aire va con relleno: una fila de la lista no cuenta sus márgenes.
                    let raya = div().w_full().pt_3().border_t_1().border_color(t.linea);
                    div().w_full().pt_3().child(raya.child(renglon(f, None))).into_any_element()
                }),
                Some(j) => filas.get(j).map(|f| renglon(f, None)),
            },
        };
        dibujo.unwrap_or_else(|| div().into_any_element())
    }

    fn aprieta(&mut self, e: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.foco, cx);
        self.marca.apretar(e);
        cx.notify();
    }

    fn cabeza(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let t = cx.global::<Tema>();
        let boton = |id: &'static str, ic: &'static str, ayuda: &'static str| piezas::accion(id, ic, t.apagado, t).tooltip(cartel(ayuda));
        let ruta = self.fuente.ruta();
        let abrir = |como: &'static str, ruta: Option<String>| {
            cx.listener(move |_, _, _, cx| {
                if let Some(r) = &ruta {
                    cx.emit(Suceso::AbrirEn(como, r.clone()))
                }
            })
        };
        let con_texto = !self.crudo.is_empty();
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap_1()
            .h(med(if self.al_frente { 48. } else { 38. }))
            .pl(med(if self.al_frente { 20. } else { 12. }))
            .pr_2()
            .border_b_1()
            .border_color(t.linea)
            .child(
                div()
                    .id("titulo")
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .when(!self.al_frente, |d| d.text_size(med(12.)).text_color(t.apagado))
                    .child(self.fuente.titulo())
                    .tooltip(cartel(self.fuente.titulo())),
            )
            .child(boton("actualizar", "reiniciar", tr!("Actualizar", "Refresh")).on_click(cx.listener(|v, _, _, cx| v.cargar(cx))))
            // Lo que no corresponde se apaga en su lugar.
            .child(piezas::apagable(
                div().child(
                    boton("copiar-todo", "copiar", tr!("Copiar todo el texto")).on_click(cx.listener(|v, _, _, cx| {
                        crate::portapapeles::copiar(v.crudo.to_string(), cx);
                    })),
                ),
                con_texto,
            ))
            .child(piezas::apagable(
                div()
                    .flex()
                    .gap_1()
                    .child(boton("vscode", "vscode", tr!("Abrir en VS Code")).on_click(abrir("vscode", ruta.clone())))
                    .child(boton("carpeta", "carpeta", tr!("Mostrar en la carpeta")).on_click(abrir("folder", ruta.clone()))),
                ruta.is_some(),
            ))
            .children(self.fuente.url().map(|u| {
                boton("navegador", "afuera", tr!("Abrir en GitHub"))
                    .on_click(cx.listener(move |_, _, _, cx| cx.emit(Suceso::AbrirEn("browser", u.clone()))))
            }))
            .when(self.al_frente, |d| {
                d.child(boton("cerrar", "cerrar", tr!("Cerrar (Esc)")).on_click(cx.listener(|_, _, _, cx| cx.emit(Suceso::Cerrar))))
            })
    }
}

fn hoja(r: &Renglon) -> Rc<Hoja> {
    if r.tono == Tono::Cabecera {
        // Las rutas de un diff llevan a/ y b/ adelante: como enlace no abrirían nada.
        return Rc::new(Hoja {
            n: 1,
            texto: r.texto.clone(),
            ..Default::default()
        });
    }
    Hoja::llana(1, r.texto.clone(), "")
}

impl Leible for Visor {
    fn seleccion(&mut self) -> &mut Seleccion {
        &mut self.marca
    }
    fn lista(&self) -> &ListState {
        &self.lista
    }
    fn correr(&mut self, cuanto: Pixels) {
        self.lista.scroll_by(cuanto);
    }
    fn abrir(&mut self, _: Clave, cosa: Cosa, donde: Point<Pixels>, cx: &mut Context<Self>) {
        let pistas = self.pistas();
        cx.emit(Suceso::Toque(Toque::Abrir { cosa, pistas, donde }));
    }
}

impl Render for Visor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let oido = oido(self, cx.entity(), window, cx);
        let cabeza = self.con_cabeza.then(|| self.cabeza(cx).into_any_element());
        let letra = cx.global::<Lectura>().letra;
        let t = cx.global::<Tema>();
        let aviso = |x: SharedString| div().p_5().text_color(t.apagado).child(x).into_any_element();
        let cuerpo = match &self.estado {
            Estado::Cargando => aviso(tr!("Cargando…").into()),
            Estado::Falla(e) => aviso(e.clone()),
            Estado::Imagen(i) => div()
                .size_full()
                .p_4()
                .child(img(ImageSource::Image(i.clone())).size_full().object_fit(ObjectFit::ScaleDown))
                .into_any_element(),
            Estado::Texto(_) if self.cuantas() == 0 => aviso(match self.fuente {
                Fuente::Suelto { .. } => tr!("Sin descripción.").into(),
                Fuente::Archivo { .. } => tr!("El archivo está vacío.").into(),
                _ => tr!("Sin diferencias de texto: es binario o solo cambiaron los permisos.").into(),
            }),
            Estado::Texto(_) => div()
                .id("hojas")
                .size_full()
                .on_mouse_down(MouseButton::Left, cx.listener(Self::aprieta))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(|v, e: &MouseDownEvent, _, cx| {
                        let cosa = v.marca.cosa_en(e.position).map(|x| x.1);
                        let (pistas, donde) = (v.pistas(), e.position);
                        cx.emit(Suceso::Toque(Toque::Menu { cosa, pistas, donde }));
                    }),
                )
                .child(
                    list(self.lista.clone(), cx.processor(|v, i, _, cx| v.fila(i, cx)))
                        .py_3()
                        .size_full(),
                )
                .into_any_element(),
        };
        div()
            .id("visor")
            .track_focus(&self.foco)
            .on_key_down(cx.listener(Self::tecla))
            .size_full()
            .flex()
            .flex_col()
            .text_size(med(letra))
            .line_height(relative(1.55))
            .children(cabeza)
            .child(div().relative().flex_1().min_h_0().child(oido).child(cuerpo))
            .when(self.cortado, |d| {
                d.child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap_2()
                        .px_3()
                        .h(med(32.))
                        .border_t_1()
                        .border_color(t.linea)
                        .text_size(med(12.))
                        .text_color(t.aviso)
                        .child(icono("ficha", t.aviso))
                        .child(tr!("Se muestran los primeros 300 KB. Abrilo en VS Code para verlo entero.")),
                )
            })
    }
}
