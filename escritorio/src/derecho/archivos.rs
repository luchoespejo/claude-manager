//! Los archivos de la carpeta de la sesión, con lo que git dice de cada uno.
use std::{collections::HashMap, rc::Rc};

use gpui::{
    AnyElement, Context, EventEmitter, InteractiveElement, IntoElement, MouseButton, MouseDownEvent, ParentElement, Render, ScrollStrategy,
    SharedString, StatefulInteractiveElement, Styled, Task, UniformListScrollHandle, Window, div, prelude::FluentBuilder, uniform_list,
};
use serde::Deserialize;

use super::{
    Pedir,
    git::{Marcas, Repo, marcas_en, que_paso},
    renglon, tinta_letra,
};
use crate::{
    api::{Resuelta, Servidor, Sesion},
    medida::med,
    piezas::{accion, sin_nada},
    tema::Tema,
    ventana::{cartel, icono, olvidar_carteles},
    visor::{Fuente, Tipo, tipo},
};

#[derive(Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
struct Carpeta {
    path: String,
    entries: Vec<Entrada>,
}

#[derive(Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
struct Entrada {
    name: String,
    dir: bool,
    #[serde(skip)]
    borrada: bool, // ya no está en la carpeta, pero git la recuerda
}

pub struct Archivos {
    serv: Servidor,
    sesion: String,
    cwd: String,
    lugares: HashMap<String, String>, // en qué carpeta quedó cada sesión
    carpeta: Option<Carpeta>,
    vistas: Rc<Vec<Entrada>>,
    marcas: Marcas,
    error: Option<SharedString>,
    rollo: UniformListScrollHandle,
    carga: Option<Task<()>>,
}
impl EventEmitter<Pedir> for Archivos {}

fn junto(carpeta: &str, nombre: &str) -> String {
    match carpeta {
        "." | "" => nombre.to_string(),
        c => format!("{c}/{nombre}"),
    }
}

/// Lo que hay en la carpeta y lo que se borró de ella: que un archivo no desaparezca sin avisar.
fn con_borradas(c: &Carpeta, m: &Marcas) -> Vec<Entrada> {
    let borradas = m.archivos.iter().filter(|(_, l)| *l == "D").filter_map(|(ruta, _)| {
        let (donde, nombre) = ruta.rsplit_once('/').unwrap_or((".", ruta));
        let suya = donde == c.path && !c.entries.iter().any(|e| e.name == nombre);
        suya.then(|| Entrada {
            name: nombre.to_string(),
            dir: false,
            borrada: true,
        })
    });
    let mut v: Vec<Entrada> = c.entries.iter().cloned().chain(borradas).collect();
    v.sort_by_cached_key(|e| (!e.dir, e.name.to_lowercase()));
    v
}

impl Archivos {
    pub fn new(serv: Servidor) -> Self {
        Self {
            serv,
            sesion: String::new(),
            cwd: String::new(),
            lugares: HashMap::new(),
            carpeta: None,
            vistas: Rc::default(),
            marcas: Marcas::default(),
            error: None,
            rollo: UniformListScrollHandle::new(),
            carga: None,
        }
    }

    pub fn poner(&mut self, s: &Sesion, cx: &mut Context<Self>) {
        if self.sesion != s.id || self.cwd != s.cwd {
            (self.sesion, self.cwd) = (s.id.clone(), s.cwd.clone());
            (self.carpeta, self.vistas, self.error, self.carga) = (None, Rc::default(), None, None);
            self.marcas = Marcas::default();
            cx.notify();
        }
    }

    pub fn poner_repo(&mut self, r: &Repo, cx: &mut Context<Self>) {
        let m = marcas_en(r, &self.cwd);
        if m != self.marcas {
            self.marcas = m;
            self.juntar();
            cx.notify();
        }
    }

    fn juntar(&mut self) {
        self.vistas = Rc::new(self.carpeta.as_ref().map(|c| con_borradas(c, &self.marcas)).unwrap_or_default());
    }

    fn lugar(&self) -> String {
        self.lugares.get(&self.sesion).cloned().unwrap_or_else(|| ".".into())
    }

    /// Vuelve a leer la carpeta donde se está. Solo se redibuja si cambió algo.
    pub fn leer(&mut self, cx: &mut Context<Self>) {
        self.ir(self.lugar(), cx);
    }

    fn ir(&mut self, ruta: String, cx: &mut Context<Self>) {
        let (s, id, pedida) = (self.serv.clone(), self.sesion.clone(), ruta.clone());
        let t = cx
            .background_executor()
            .spawn(async move { s.leer_con::<Carpeta>(&format!("/api/sessions/{id}/files"), &[("path", &ruta)]) });
        self.carga = Some(cx.spawn(async move |this, cx| {
            let r = t.await;
            this.update(cx, |a, cx| match r {
                Ok(c) => {
                    a.lugares.insert(a.sesion.clone(), c.path.clone());
                    if a.carpeta.as_ref() == Some(&c) && a.error.is_none() {
                        return;
                    }
                    let otra = a.carpeta.as_ref().is_none_or(|x| x.path != c.path);
                    (a.carpeta, a.error) = (Some(c), None);
                    a.juntar();
                    if otra {
                        a.rollo.scroll_to_item(0, ScrollStrategy::Top);
                    }
                    cx.notify();
                }
                // La carpeta donde se estaba ya no existe: se vuelve a la de la sesión en vez de quedar trabado.
                Err(_) if pedida != "." => a.ir(".".into(), cx),
                Err(e) => {
                    (a.carpeta, a.error) = (None, Some(format!("{e:#}").into()));
                    cx.notify();
                }
            })
            .ok();
        }));
    }

    fn entera(&self, rel: &str) -> String {
        match rel {
            "." => self.cwd.clone(),
            r => format!("{}/{r}", self.cwd.trim_end_matches('/')),
        }
    }

    fn fila(&self, e: &Entrada, i: usize, cx: &Context<Self>) -> AnyElement {
        let t = cx.global::<Tema>();
        let rel = junto(&self.lugar(), &e.name);
        let letra = self.marcas.archivos.get(&rel).cloned();
        let adentro = self.marcas.carpetas.get(&rel).copied().unwrap_or(0);
        let ayuda = match (&letra, adentro) {
            (Some(l), _) => format!("{rel} · {}", que_paso(l)),
            (_, 1) => trf!("{rel} · 1 archivo con cambios", "{rel} · 1 changed file"),
            (_, n) if n > 1 => trf!("{rel} · {n} archivos con cambios", "{rel} · {n} changed files"),
            _ => rel.clone(),
        };
        let tinta = letra.as_deref().map_or(t.texto, |l| tinta_letra(l, t));
        let (dir, borrada) = (e.dir, e.borrada);
        let (r1, r2, r3) = (rel.clone(), self.entera(&rel), rel);
        renglon(("archivo", i), 0, t)
            .child(icono(
                if e.dir { "carpeta" } else { "archivo" },
                if e.dir { t.acento } else { t.apagado },
            ))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(tinta)
                    .when(borrada, |d| d.line_through())
                    .child(e.name.clone()),
            )
            .when(adentro > 0, |d| {
                d.child(div().flex_none().size(med(6.)).mx(med(3.)).rounded_full().bg(t.aviso))
            })
            .children(letra.map(|l| div().flex_none().w(med(12.)).text_center().text_color(tinta).child(l)))
            .tooltip(cartel(ayuda))
            .on_click(cx.listener(move |a, _, window, cx| match (borrada, dir) {
                (true, _) => {}
                (_, true) => {
                    olvidar_carteles(window, cx);
                    a.ir(r1.clone(), cx)
                }
                _ => {
                    let (sesion, ruta) = (a.sesion.clone(), r2.clone());
                    cx.emit(Pedir::new(move |v, window, cx| match tipo(&ruta) {
                        Tipo::Afuera => v.abrir_en("default", &ruta, cx),
                        _ => {
                            let f = Fuente::Archivo {
                                sesion: sesion.clone(),
                                ruta: ruta.clone(),
                                linea: 0,
                            };
                            v.ver(f, true, window, cx)
                        }
                    }));
                }
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |a, e: &MouseDownEvent, _, cx| {
                    let r = Resuelta {
                        path: a.entera(&r3),
                        exists: !borrada,
                        dir,
                        candidates: vec![],
                    };
                    let (sesion, rel, donde) = (a.sesion.clone(), r3.clone(), e.position);
                    cx.emit(Pedir::new(move |v, window, cx| {
                        v.menu_archivo(&sesion, &r, Some(&rel), donde, window, cx)
                    }));
                }),
            )
            .into_any_element()
    }
}

impl Render for Archivos {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.global::<Tema>();
        let lugar = self.lugar();
        let partes: Vec<&str> = lugar.split('/').filter(|p| *p != ".").collect();
        let raiz = crate::sistema::con_barras(&self.cwd)
            .trim_end_matches('/')
            .rsplit('/')
            .next()
            .unwrap_or("/")
            .to_string();
        let mut migas = vec![(raiz, ".".to_string())];
        migas.extend(partes.iter().enumerate().map(|(i, p)| (p.to_string(), partes[..=i].join("/"))));
        let ultima = migas.len() - 1;
        let tinta = t.texto;
        let migas = migas.into_iter().enumerate().map(|(i, (nombre, ruta))| {
            div()
                .flex()
                .min_w_0()
                .when(i > 0, |d| d.child(div().px_1().text_color(t.tenue).child("/")))
                .child(
                    div()
                        .id(("miga", i))
                        .min_w_0()
                        .truncate()
                        .text_color(if i == ultima { t.texto } else { t.apagado })
                        .cursor_pointer()
                        .hover(move |d| d.text_color(tinta))
                        .child(nombre)
                        .on_click(cx.listener(move |a, _, window, cx| {
                            olvidar_carteles(window, cx);
                            a.ir(ruta.clone(), cx)
                        })),
                )
        });
        let aca = self.entera(&lugar);
        let (a1, a2) = (aca.clone(), aca);
        let cabeza = div()
            .flex()
            .flex_none()
            .items_center()
            .h(med(40.))
            .pl_3()
            .pr_2()
            .child(div().flex().flex_1().min_w_0().overflow_hidden().children(migas))
            .child(
                accion("f-code", "vscode", t.apagado, t)
                    .tooltip(cartel(tr!("Abrir esta carpeta en VS Code")))
                    .on_click(cx.listener(move |_, _, _, cx| {
                        let r = a1.clone();
                        cx.emit(Pedir::new(move |v, _, cx| v.abrir_en("vscode", &r, cx)));
                    })),
            )
            .child(
                accion("f-dir", "carpeta", t.apagado, t)
                    .tooltip(cartel(tr!("Abrir la carpeta")))
                    .on_click(cx.listener(move |_, _, _, cx| {
                        let r = a2.clone();
                        cx.emit(Pedir::new(move |v, _, cx| v.abrir_en("folder", &r, cx)));
                    })),
            );
        let cuerpo = match (&self.error, &self.carpeta) {
            (Some(e), _) => sin_nada(tr!("No se pudo leer la carpeta"), e.clone(), t).into_any_element(),
            (_, None) => div().p_4().text_color(t.apagado).child(tr!("Leyendo…")).into_any_element(),
            _ if self.vistas.is_empty() => sin_nada(tr!("Carpeta vacía"), "", t).into_any_element(),
            _ => {
                let filas = cx.processor(|a, r: std::ops::Range<usize>, _, cx| {
                    let v = a.vistas.clone();
                    r.filter_map(|i| Some(a.fila(v.get(i)?, i, cx))).collect::<Vec<_>>()
                });
                uniform_list("archivos", self.vistas.len(), filas)
                    .size_full()
                    .px_1()
                    .track_scroll(&self.rollo)
                    .into_any_element()
            }
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(cabeza)
            .child(div().flex_1().min_h_0().pb_2().child(cuerpo))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn los_borrados_siguen_en_su_carpeta() {
        let e = |name: &str, dir| Entrada {
            name: name.into(),
            dir,
            borrada: false,
        };
        let c = Carpeta {
            path: "src".into(),
            entries: vec![e("Zeta", false), e("app", true), e("beta", false)],
        };
        let mut m = Marcas::default();
        for r in ["src/chau.rs", "otra/x", "src/app/y"] {
            m.archivos.insert(r.into(), "D".into());
        }
        let v: Vec<_> = con_borradas(&c, &m).into_iter().map(|e| (e.name, e.borrada)).collect();
        let s = |n: &str, b| (n.to_string(), b);
        assert_eq!(v, [s("app", false), s("beta", false), s("chau.rs", true), s("Zeta", false)]);
    }
}
