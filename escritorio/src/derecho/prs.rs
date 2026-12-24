//! Los pull requests abiertos del repo de la sesión. El detalle se ve al frente, con lugar para el diff.
use gpui::{
    Context, EventEmitter, InteractiveElement, IntoElement, MouseButton, MouseDownEvent, ParentElement, Render, StatefulInteractiveElement,
    Styled, Task, Window, div,
};
use serde::Deserialize;

use super::Pedir;
use crate::{
    api::{Servidor, nulo},
    fecha,
    medida::med,
    piezas::{accion, estado, sin_nada},
    prs::{Pr, checks, estados},
    tema::Tema,
    ventana::{acercar, cartel, icono},
    visor::Fuente,
};

#[derive(Clone, Default, Deserialize)]
#[serde(default)]
struct Uno {
    #[serde(flatten)]
    pr: Pr,
    conflicts: bool,
    files: usize,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Datos {
    #[serde(deserialize_with = "nulo")]
    prs: Vec<Uno>,
    error: String,
    at: i64, // milisegundos
}

/// dueño/nombre, de una URL como https://github.com/acme/web/pull/7.
fn repo_de(url: &str) -> String {
    let partes: Vec<&str> = url.split('/').skip(3).take(2).collect();
    partes.join("/")
}

pub struct Prs {
    serv: Servidor,
    sesion: String,
    en_git: bool,
    datos: Option<Datos>,
    carga: Option<Task<()>>,
}
impl EventEmitter<Pedir> for Prs {}

impl Prs {
    pub fn new(serv: Servidor) -> Self {
        Self {
            serv,
            sesion: String::new(),
            en_git: false,
            datos: None,
            carga: None,
        }
    }

    pub fn poner(&mut self, sesion: &str, en_git: bool, cx: &mut Context<Self>) {
        if self.sesion != sesion {
            (self.sesion, self.datos, self.carga) = (sesion.into(), None, None);
        }
        self.en_git = en_git;
        cx.notify();
    }

    /// Al ponerlo a la vista. Lo que ya se trajo alcanza hasta que se pida actualizar.
    pub fn mostrar(&mut self, cx: &mut Context<Self>) {
        if self.carga.is_none() && self.en_git {
            self.leer(false, cx);
        }
    }

    fn leer(&mut self, de_nuevo: bool, cx: &mut Context<Self>) {
        let (s, id) = (self.serv.clone(), self.sesion.clone());
        let ruta = format!("/api/sessions/{id}/prs{}", if de_nuevo { "?refresh=1" } else { "" });
        let t = cx.background_executor().spawn(async move { s.leer::<Datos>(&ruta) });
        self.carga = Some(cx.spawn(async move |this, cx| {
            let r = t.await;
            this.update(cx, |p, cx| {
                let mut d = r.unwrap_or_else(|e| Datos {
                    error: format!("{e:#}"),
                    ..Default::default()
                });
                for u in &mut d.prs {
                    u.pr.repo = repo_de(&u.pr.url);
                    u.pr.mergeable = if u.conflicts { "conflicts" } else { "unknown" }.into();
                }
                match &mut p.datos {
                    // Lo de antes se sigue viendo, con el aviso.
                    Some(antes) if !d.error.is_empty() && d.prs.is_empty() => antes.error = d.error,
                    x => *x = Some(d),
                }
                p.carga = Some(Task::ready(()));
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    fn fila(&self, u: &Uno, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let t = cx.global::<Tema>();
        let p = &u.pr;
        let (encima, menu) = (t.encima, p.clone());
        let f = Fuente::Pr {
            ruta: format!("/api/sessions/{}/prs/{}", self.sesion, p.number),
            titulo: p.title.clone(),
            url: p.url.clone(),
            sesion: self.sesion.clone(),
        };
        let archivos = if u.files == 1 {
            tr!("1 archivo", "1 file").into()
        } else {
            trf!("{} archivos", "{} files", u.files)
        };
        let chips = estados(p.draft, &p.review, u.conflicts, t);
        let del_check = checks(&p.checks, t).map(|(ic, texto, c)| {
            div()
                .id("check")
                .flex_none()
                .child(icono(ic, c))
                .tooltip(cartel(format!("Checks: {}", texto.to_lowercase())))
        });
        div()
            .id(("pr", p.number as usize))
            .px_3()
            .py_2()
            .rounded_md()
            .cursor_pointer()
            .hover(move |d| d.bg(encima))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().flex_none().text_color(t.apagado).child(format!("#{}", p.number)))
                    .child(div().flex_1().min_w_0().truncate().child(p.title.clone()))
                    .children(del_check),
            )
            .child(
                div()
                    .truncate()
                    .text_size(med(12.))
                    .text_color(t.apagado)
                    .child(format!("{} · {} → {}", p.author, p.head, p.base)),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .pt(med(3.))
                    .text_size(med(12.))
                    .text_color(t.apagado)
                    .children(chips.into_iter().map(|(x, c)| estado(x, c, t)))
                    .child(div().text_color(acercar(t.bien, t)).child(format!("+{}", p.additions)))
                    .child(div().text_color(acercar(t.mal, t)).child(format!("−{}", p.deletions)))
                    .child(format!("{archivos} · {}", fecha::hace_iso(&p.updated))),
            )
            .on_click(cx.listener(move |_, _, _, cx| {
                let f = f.clone();
                cx.emit(Pedir::new(move |v, window, cx| v.ver(f.clone(), true, window, cx)));
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |_, e: &MouseDownEvent, _, cx| {
                    let (p, donde) = (menu.clone(), e.position);
                    cx.emit(Pedir::new(move |v, window, cx| v.menu_pr(&p, donde, window, cx)));
                }),
            )
    }
}

impl Render for Prs {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.global::<Tema>();
        if !self.en_git {
            let texto = tr!("Esta carpeta no es un repositorio git, así que no tiene pull requests.");
            return sin_nada(tr!("Sin repositorio"), texto, t).into_any_element();
        }
        let cargando = self.carga.as_ref().is_none_or(|c| !c.is_ready());
        let Some(d) = &self.datos else {
            return sin_nada(tr!("Consultando GitHub…"), "", t).into_any_element();
        };
        let titulo = match d.prs.len() {
            0 => tr!("Ninguno abierto").to_string(),
            n => trf!("Abiertos · {n}", "Open · {n}"),
        };
        let cuando = match (cargando, d.at) {
            (true, _) => tr!("Consultando…").into(),
            (_, 0) => String::new(),
            (_, at) => fecha::hace(at / 1000),
        };
        let cabeza = div()
            .flex()
            .flex_none()
            .items_center()
            .gap_2()
            .h(med(44.))
            .pl_5()
            .pr_2()
            .child(div().flex_1().child(titulo))
            .child(div().text_size(med(12.)).text_color(t.apagado).child(cuando))
            .child(
                accion("prs-actualizar", "reiniciar", t.apagado, t)
                    .tooltip(cartel(tr!("Volver a consultar GitHub")))
                    .on_click(cx.listener(|p, _, _, cx| p.leer(true, cx))),
            );
        let error = (!d.error.is_empty()).then(|| {
            div().px_5().pb_3().text_color(acercar(t.mal, t)).child(trf!(
                "No se pudo consultar GitHub: {}",
                "Couldn't reach GitHub: {}",
                d.error
            ))
        });
        let nada = d.prs.is_empty() && d.error.is_empty();
        let vacio = nada.then(|| {
            div()
                .px_5()
                .text_color(t.apagado)
                .child(tr!("No hay pull requests abiertos en este repositorio."))
        });
        let filas: Vec<_> = d.prs.iter().map(|u| self.fila(u, cx)).collect();
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(cabeza)
            .children(error)
            .children(vacio)
            .child(
                div()
                    .id("prs-lista")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px_2()
                    .pb_2()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .children(filas),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lee_la_lista_de_la_carpeta() {
        let json = r#"{"repo":true,"at":5,"prs":[{"number":7,"title":"x","conflicts":true,"files":3,"url":"https://github.com/acme/web/pull/7"}]}"#;
        let d: Datos = serde_json::from_str(json).unwrap();
        assert_eq!((d.prs[0].files, d.prs[0].conflicts, d.prs[0].pr.number), (3, true, 7));
        assert_eq!(repo_de(&d.prs[0].pr.url), "acme/web");
    }
}
