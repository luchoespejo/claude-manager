//! El dibujo de la pestaña Git: la cabecera con el commit que se arma, las líneas de la lista y el grafo.
use gpui::{
    AnyElement, Context, Div, FontWeight, Hsla, InteractiveElement, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, ParentElement,
    PathBuilder, Render, SharedString, Stateful, StatefulInteractiveElement, Styled, Window, canvas, div, fill, list, point,
    prelude::FluentBuilder, px, size,
};
use serde_json::json;

use super::{Cambios, Linea, Releer, Seccion};
use crate::{
    derecho::{
        Pedir,
        git::{self, Carriles, Commit, Grupo, Marca, Rama, Repo, Suelto, que_paso},
        renglon, tinta_letra,
    },
    fecha,
    medida::{med, zoom},
    piezas::{accion, apagable, caja, principal, sin_nada},
    tema::Tema,
    ventana::{cartel, icono},
    visor::Fuente,
};

const ALTO: f32 = 26.; // de un commit en el grafo: las líneas de uno siguen en el de abajo
const PASO: f32 = 12.;

impl Cambios {
    fn cabeza(&self, r: &Repo, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let t = cx.global::<Tema>();
        let boton = |id: &'static str, ic: &'static str, ayuda: &'static str| accion(id, ic, t.apagado, t).tooltip(cartel(ayuda));
        let abrir = |como: &'static str| {
            let raiz = r.root.clone();
            cx.listener(move |_, _: &gpui::ClickEvent, _, cx| {
                let raiz = raiz.clone();
                cx.emit(Pedir::new(move |v, _, cx| v.abrir_en(como, &raiz, cx)));
            })
        };
        let en_stage = self.cuantos(Grupo::Stage);
        let ayuda = match (self.trabajando, en_stage) {
            (true, _) => tr!("Haciendo el commit…").to_string(),
            (_, 0) => tr!("Nada en stage").into(),
            (_, 1) => tr!("1 archivo en stage").into(),
            (_, n) => trf!("{n} archivos en stage", "{n} staged files"),
        };
        let con_texto = !self.mensaje.read(cx).texto().trim().is_empty();
        let commit = principal("commit", "Commit", self.trabajando, t)
            .tooltip(cartel(tr!(
                "Hace el commit de lo que está en stage (Ctrl+Enter). Corren los hooks del repo."
            )))
            .on_click(cx.listener(|c, _, _, cx| c.commitear(cx)));
        div()
            .flex()
            .flex_col()
            .flex_none()
            .px_3()
            .pb_3()
            .border_b_1()
            .border_color(t.linea)
            .child(
                div()
                    .flex()
                    .items_center()
                    .h(med(40.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(r.name.clone()),
                    )
                    .child(
                        boton("g-fetch", "traer", tr!("Traer lo nuevo del remoto (fetch: no toca tus archivos)"))
                            .on_click(cx.listener(|c, _, _, cx| c.hacer("/fetch", json!({}), Some(tr!("Fetch hecho")), cx))),
                    )
                    .child(boton("g-code", "vscode", tr!("Abrir el repo en VS Code")).on_click(abrir("vscode")))
                    .child(boton("g-dir", "carpeta", tr!("Abrir la carpeta del repo")).on_click(abrir("folder")))
                    .child(
                        boton("g-otra", "reiniciar", tr!("Actualizar", "Refresh")).on_click(cx.listener(|c, _, _, cx| {
                            c.leer_historia(cx);
                            cx.emit(Releer);
                        })),
                    ),
            )
            .child(renglon_rama(r, t))
            .child(self.caja_mensaje(window, cx))
            .child(
                div()
                    .flex()
                    .items_center()
                    .pt_2()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(med(12.))
                            .text_color(t.apagado)
                            .child(ayuda),
                    )
                    .child(apagable(div().child(commit.h(med(32.)).w(med(110.))), con_texto)),
            )
    }

    fn caja_mensaje(&self, window: &Window, cx: &Context<Self>) -> Div {
        let t = cx.global::<Tema>();
        let borde = if self.mensaje.read(cx).foco.is_focused(window) {
            t.acento
        } else {
            t.linea
        };
        div()
            .px_2()
            .py(med(6.))
            .min_h(med(58.))
            .rounded_md()
            .border_1()
            .border_color(borde)
            .cursor_text()
            // Un clic en el hueco de la caja también es para escribir.
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|c, _, window, cx| {
                    let f = c.mensaje.read(cx).foco.clone();
                    window.focus(&f, cx);
                }),
            )
            .on_key_down(cx.listener(|c, e: &KeyDownEvent, _, cx| {
                if e.keystroke.key == "enter" && e.keystroke.modifiers.control {
                    c.commitear(cx);
                    cx.stop_propagation();
                }
            }))
            .child(self.mensaje.clone())
    }

    fn linea(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(l) = self.lineas.get(i).cloned() else {
            return div().into_any_element();
        };
        let e = match l {
            Linea::Titulo(s, n, abierta) => self.titulo(s, n, abierta, cx),
            Linea::Rama(g, r) => self.rama(g, r, i, cx),
            Linea::Commit(n) => self.commit(n, i, cx),
            Linea::Detalle(n, _) => self.del_commit(n, cx),
            Linea::Tocado(n) => self.tocado(n, i, cx),
            Linea::Filtro => div()
                .flex()
                .px_2()
                .pb_2()
                .child(caja(&self.filtro, false, window, cx))
                .into_any_element(),
            Linea::Suelto(entra, n) => {
                let p = self.historia.as_ref().map(|h| &h.pendientes);
                let c = p.and_then(|p| if entra { p.incoming.get(n) } else { p.outgoing.get(n) });
                let c = c.cloned().unwrap_or_default();
                self.suelto(c, i, cx)
            }
            Linea::Sentido(texto, n) => {
                let t = cx.global::<Tema>();
                let d = div().pl(med(28.)).py_1().text_size(med(12.)).text_color(t.apagado);
                d.child(format!("{texto} ({n})")).into_any_element()
            }
            Linea::Nada(texto) => {
                let t = cx.global::<Tema>();
                div().px_3().py_2().text_color(t.apagado).child(texto).into_any_element()
            }
        };
        div().w_full().px_1().child(e).into_any_element()
    }

    fn titulo(&self, s: Seccion, n: usize, abierta: bool, cx: &Context<Self>) -> AnyElement {
        let t = cx.global::<Tema>();
        let texto = match s {
            Seccion::De(g) => g.titulo(),
            Seccion::Sincro => tr!("Entrantes y salientes"),
            Seccion::Grafo => tr!("Historia"),
        };
        let boton = match s {
            Seccion::De(Grupo::Stage) => Some(("menos", tr!("Sacar todo de stage"), Grupo::Stage)),
            Seccion::De(Grupo::Conflictos) => Some(("mas", tr!("Marcar todos como resueltos"), Grupo::Conflictos)),
            Seccion::De(g) => Some(("mas", tr!("Agregar todos a stage"), g)),
            _ => None,
        };
        renglon(texto, 0, t)
            .h(med(32.))
            .child(icono(if abierta { "abajo" } else { "derecha" }, t.apagado))
            .child(
                div()
                    .text_size(med(12.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .when(s == Seccion::De(Grupo::Conflictos), |d| d.text_color(t.mal))
                    .child(texto),
            )
            .child(div().flex_1().text_size(med(12.)).text_color(t.apagado).child(n.to_string()))
            .children(boton.map(|(ic, ayuda, g)| {
                accion("todos", ic, t.apagado, t)
                    .size(med(24.))
                    .tooltip(cartel(ayuda))
                    .on_click(cx.listener(move |c, _, _, cx| {
                        cx.stop_propagation();
                        c.mover_todo(g, cx);
                    }))
            }))
            .on_click(cx.listener(move |c, _, _, cx| {
                if !c.plegadas.remove(&s) {
                    c.plegadas.insert(s);
                }
                c.armar(cx);
            }))
            .into_any_element()
    }

    fn rama(&self, g: Grupo, r: Rama, i: usize, cx: &Context<Self>) -> AnyElement {
        let t = cx.global::<Tema>();
        let (nivel, nombre, cual) = match r {
            Rama::Carpeta {
                nivel,
                nombre,
                ruta,
                cerrada,
            } => {
                return renglon(("rama", i), nivel + 1, t)
                    .text_color(t.apagado)
                    .child(icono(if cerrada { "derecha" } else { "abajo" }, t.apagado))
                    .child(div().flex_1().min_w_0().truncate().child(nombre))
                    .on_click(cx.listener(move |c, _, _, cx| {
                        let suyas = c.cerradas.entry(g).or_default();
                        if !suyas.remove(&ruta) {
                            suyas.insert(ruta.clone());
                        }
                        c.armar(cx);
                    }))
                    .into_any_element();
            }
            Rama::Archivo { nivel, nombre, cual } => (nivel, nombre, cual),
        };
        let Some(a) = self.repo.as_ref().and_then(|r| r.files.get(cual)).cloned() else {
            return div().into_any_element();
        };
        let letra = g.letra(&a).to_string();
        let tinta = tinta_letra(&letra, t);
        let de = if a.orig.is_empty() {
            String::new()
        } else {
            format!("{} → ", a.orig)
        };
        let ayuda = format!("{de}{} · {}", a.path, que_paso(&letra));
        let (f, rutas, grupo) = (
            self.diff(&a.path, g.modo(), ""),
            git::rutas(&a, g),
            SharedString::from(format!("rama-{i}")),
        );
        let (ic, que) = match g {
            Grupo::Stage => ("menos", tr!("Sacar de stage")),
            Grupo::Conflictos => ("mas", tr!("Marcar como resuelto")),
            _ => ("mas", tr!("Agregar a stage")),
        };
        renglon(("rama", i), nivel + 1, t)
            .group(grupo.clone())
            .child(icono("archivo", t.apagado))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .when(letra == "D", |d| d.line_through().text_color(t.apagado))
                    .child(nombre),
            )
            .child(
                accion(("mover", i), ic, t.texto, t)
                    .size(med(24.))
                    .opacity(0.)
                    .group_hover(grupo, |d| d.opacity(1.))
                    .tooltip(cartel(que))
                    .on_click(cx.listener(move |c, _, _, cx| {
                        cx.stop_propagation();
                        c.mover(g, rutas.clone(), cx);
                    })),
            )
            .child(div().flex_none().w(med(12.)).text_center().text_color(tinta).child(letra))
            .tooltip(cartel(ayuda))
            .on_click(cx.listener(move |_, _, _, cx| {
                let f = f.clone();
                cx.emit(Pedir::new(move |v, window, cx| v.ver(f.clone(), true, window, cx)));
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |c, e: &MouseDownEvent, _, cx| c.menu_cambio(&a, g, e, cx)),
            )
            .into_any_element()
    }

    fn suelto(&self, c: Suelto, i: usize, cx: &Context<Self>) -> AnyElement {
        let t = cx.global::<Tema>();
        let cuando = c.at.parse().map(fecha::hace).unwrap_or_default();
        let ayuda = format!("{} · {} · {cuando}", c.subject, c.author);
        let commit = Commit {
            hash: c.hash.clone(),
            subject: c.subject.clone(),
            ..Default::default()
        };
        let f = Fuente::Commit {
            sesion: self.sesion.clone(),
            hash: c.hash.clone(),
            asunto: c.subject.clone(),
        };
        renglon(("suelto", i), 1, t)
            .child(
                div()
                    .flex_none()
                    .text_color(t.apagado)
                    .child(c.hash.chars().take(7).collect::<String>()),
            )
            .child(div().flex_1().min_w_0().truncate().child(c.subject))
            .tooltip(cartel(ayuda))
            .on_click(cx.listener(move |_, _, _, cx| {
                let f = f.clone();
                cx.emit(Pedir::new(move |v, window, cx| v.ver(f.clone(), true, window, cx)));
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |x, e: &MouseDownEvent, _, cx| x.menu_commit(&commit, e, cx)),
            )
            .into_any_element()
    }

    fn commit(&self, n: usize, i: usize, cx: &Context<Self>) -> AnyElement {
        let t = cx.global::<Tema>();
        let Some((h, c)) = self.historia.as_ref().and_then(|h| Some((h, h.grafo.commits.get(n)?))) else {
            return div().into_any_element();
        };
        // Con un filtro faltan commits en el medio: las líneas unirían lo que no está unido.
        let filtrado = !self.filtro.read(cx).texto().trim().is_empty();
        let grafo = h
            .carriles
            .get(n)
            .filter(|_| !filtrado)
            .map(|x| dibujar(x.clone(), h.ancho, c.hash == h.grafo.head, colores(t), t.barra));
        let marcas = git::marcas(&c.refs).into_iter().map(|m| {
            let (tinta, texto) = match m {
                Marca::Actual(x) => (t.acento, x),
                Marca::Rama(x) => (t.bien, x),
                Marca::Remota(x) => (t.apagado, x),
                Marca::Tag(x) => (t.aviso, x),
            };
            let d = div().flex_none().max_w(med(110.)).truncate().px(med(5.)).rounded(med(4.));
            d.bg(tinta.opacity(0.16))
                .text_size(med(11.))
                .text_color(crate::ventana::acercar(tinta, t))
                .child(texto)
        });
        let abierto = self.abierto.as_ref() == Some(&c.hash);
        let cuando = fecha::hace(c.at);
        let refs = if c.refs.is_empty() {
            String::new()
        } else {
            format!(" · {}", c.refs)
        };
        let corto: String = c.hash.chars().take(8).collect();
        let ayuda = format!("{corto} · {} · {} · {cuando}{refs}", c.subject, c.author);
        let (hash, commit) = (c.hash.clone(), c.clone());
        renglon(("commit", i), 0, t)
            .h(med(ALTO))
            .when(!filtrado, |d| d.pl_0())
            .when(abierto, |d| d.bg(t.elegido))
            .children(grafo)
            .child(
                div()
                    .flex()
                    .flex_none()
                    .gap_1()
                    .max_w(med(150.))
                    .overflow_hidden()
                    .when(c.refs.is_empty(), |d| d.hidden())
                    .children(marcas),
            )
            .child(div().flex_1().min_w_0().truncate().child(c.subject.clone()))
            .child(
                div()
                    .flex_none()
                    .text_size(med(11.5))
                    .text_color(t.apagado)
                    .child(cuando.trim_start_matches("hace ").trim_end_matches(" ago").to_string()),
            )
            .tooltip(cartel(ayuda))
            .on_click(cx.listener(move |c, _, _, cx| c.desplegar(hash.clone(), cx)))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |x, e: &MouseDownEvent, _, cx| x.menu_commit(&commit, e, cx)),
            )
            .into_any_element()
    }

    fn del_commit(&self, n: usize, cx: &Context<Self>) -> AnyElement {
        let t = cx.global::<Tema>();
        let hash = self.historia.as_ref().and_then(|h| h.grafo.commits.get(n)).map(|c| c.hash.clone());
        let corto: String = hash.unwrap_or_default().chars().take(10).collect();
        let d = div().px_3().pt_2().pb_1().flex().flex_col().gap_1();
        let Some(x) = &self.detalle else {
            return d.text_color(t.apagado).child(tr!("Leyendo…")).into_any_element();
        };
        let meta = div().text_size(med(12.)).text_color(t.apagado);
        d.child(x.message.trim().to_string())
            .child(meta.child(format!("{corto} · {} · {}", x.author, x.date)))
            .when(x.files.is_empty(), |d| {
                let nota = div().text_size(med(12.)).text_color(t.apagado);
                d.child(nota.child(tr!("No toca archivos: es un merge o un commit vacío.")))
            })
            .into_any_element()
    }

    fn tocado(&self, n: usize, i: usize, cx: &Context<Self>) -> AnyElement {
        let t = cx.global::<Tema>();
        let Some(x) = self.detalle.as_ref().and_then(|d| d.files.get(n)).cloned() else {
            return div().into_any_element();
        };
        let letra: String = x.status.chars().take(1).collect(); // un renombrado viene con su parecido: R100
        let f = self.diff(&x.path, "commitfile", self.abierto.as_deref().unwrap_or_default());
        let (donde, nombre) = x.path.rsplit_once('/').unwrap_or(("", &x.path));
        let de = if x.orig.is_empty() {
            String::new()
        } else {
            format!("{} → ", x.orig)
        };
        renglon(("tocado", i), 0, t)
            .pl_3()
            .child(div().flex_none().max_w(med(200.)).truncate().child(nombre.to_string()))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(med(12.))
                    .text_color(t.apagado)
                    .child(donde.to_string()),
            )
            .child(
                div()
                    .flex_none()
                    .w(med(12.))
                    .text_center()
                    .text_color(tinta_letra(&letra, t))
                    .child(letra.clone()),
            )
            .tooltip(cartel(format!("{de}{} · {}", x.path, que_paso(&letra))))
            .on_click(cx.listener(move |_, _, _, cx| {
                let f = f.clone();
                cx.emit(Pedir::new(move |v, window, cx| v.ver(f.clone(), true, window, cx)));
            }))
            .into_any_element()
    }
}

/// En qué rama está el repo y cuánto le lleva o le debe al remoto.
fn renglon_rama(r: &Repo, t: &Tema) -> Stateful<Div> {
    let rama = if r.detached {
        tr!("HEAD suelto", "detached HEAD")
    } else {
        &r.branch
    };
    let sigue = if r.upstream.is_empty() {
        tr!("La rama no sigue a ninguna del remoto").to_string()
    } else {
        trf!("Sigue a {}", "Tracks {}", r.upstream)
    };
    let flecha = |signo: &str, n: u32| {
        let c = if n > 0 { t.texto } else { t.tenue };
        div().flex_none().text_color(c).child(format!("{signo}{n}"))
    };
    div()
        .id("g-rama")
        .flex()
        .items_center()
        .gap_2()
        .pb_3()
        .text_size(med(12.5))
        .child(icono("rama", t.apagado))
        .child(div().min_w_0().truncate().child(rama.to_string()))
        .child(div().flex_1())
        .map(|d| {
            if r.upstream.is_empty() {
                d.child(div().flex_none().text_color(t.apagado).child(tr!("sin remoto")))
            } else {
                d.child(flecha("↑", r.ahead)).child(flecha("↓", r.behind))
            }
        })
        .tooltip(cartel(sigue))
}

/// Los del tema de la terminal: ya están elegidos para distinguirse sobre este fondo.
fn colores(t: &Tema) -> [Hsla; 6] {
    [4, 2, 3, 5, 6, 1].map(|i| {
        let c = t.ansi[i];
        gpui::rgb(u32::from_be_bytes([0, c.r, c.g, c.b])).into()
    })
}

fn dibujar(f: Carriles, ancho: usize, actual: bool, tintas: [Hsla; 6], fondo: Hsla) -> impl IntoElement {
    let pinta = move |caja: gpui::Bounds<gpui::Pixels>, _: (), window: &mut Window, _: &mut gpui::App| {
        let z = zoom(window);
        let x = |i: usize| caja.left() + px(10. + PASO * i as f32) * z;
        let (arriba, medio, abajo) = (caja.top(), caja.center().y, caja.bottom());
        let tinta = |i: usize| tintas[i % tintas.len()];
        let mut trazo = |de: usize, y1, a: usize, y2, c: Hsla| {
            // Lo que no entra se corta en el borde: no tiene que pisar el texto.
            if de.max(a) >= ancho {
                return;
            }
            let mut p = PathBuilder::stroke(px(1.5) * z);
            p.move_to(point(x(de), y1));
            if de == a {
                p.line_to(point(x(a), y2));
            } else {
                let m = (y1 + y2) / 2.;
                p.cubic_bezier_to(point(x(a), y2), point(x(de), m), point(x(a), m));
            }
            if let Ok(p) = p.build() {
                window.paint_path(p, c);
            }
        };
        for i in f.pasan.iter().copied() {
            trazo(i, arriba, i, abajo, tinta(i));
        }
        for i in f.llegan.iter().copied() {
            trazo(i, arriba, f.propio, medio, tinta(i));
        }
        for i in f.salen.iter().copied() {
            trazo(f.propio, medio, i, abajo, tinta(i));
        }
        if f.viene {
            trazo(f.propio, arriba, f.propio, medio, tinta(f.propio));
        }
        if f.sigue {
            trazo(f.propio, medio, f.propio, abajo, tinta(f.propio));
        }
        if f.propio < ancho {
            let mut punto = |radio: f32, c: Hsla| {
                let r = px(radio) * z;
                let b = gpui::Bounds::new(point(x(f.propio) - r, medio - r), size(r * 2., r * 2.));
                window.paint_quad(fill(b, c).corner_radii(r));
            };
            // Donde se está parado: un anillo.
            punto(if actual { 5. } else { 3.5 }, tinta(f.propio));
            if actual {
                punto(3., fondo);
            }
        }
    };
    canvas(|_, _, _| (), pinta).flex_none().h_full().w(med(8. + PASO * ancho as f32))
}

impl Render for Cambios {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let caja = div().size_full().flex().flex_col();
        let Some(r) = self.repo.clone() else {
            let t = cx.global::<Tema>();
            return caja.child(div().p_4().text_color(t.apagado).child(tr!("Leyendo el repositorio…")));
        };
        if !r.repo {
            let t = cx.global::<Tema>();
            let nada = match r.error.contains("not a git repository") {
                true => sin_nada(tr!("Sin repositorio"), tr!("Esta carpeta no está dentro de un repositorio git."), t),
                false => sin_nada(tr!("No se pudo leer el repositorio"), r.error.clone(), t),
            };
            return caja.child(nada);
        }
        let cabeza = self.cabeza(&r, window, cx);
        let filas = cx.processor(|c, i, window, cx| c.linea(i, window, cx));
        caja.child(cabeza)
            .child(div().flex_1().min_h_0().child(list(self.lista.clone(), filas).py_2().size_full()))
    }
}
