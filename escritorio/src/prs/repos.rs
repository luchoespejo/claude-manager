//! Qué repos se ven de cada dueño. Se edita una copia y se guarda todo junto: cancelar no deja nada a medias.
use std::{
    collections::{HashMap, HashSet},
    rc::Rc,
};

use gpui::{
    AnyElement, App, AppContext, Context, Entity, EventEmitter, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent, ParentElement,
    Render, SharedString, StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, uniform_list,
};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Ocultos, esta};
use crate::{
    api::{Servidor, codificar, nulo},
    campo::{Cambio, Campo},
    derecho::Pedir,
    medida::med,
    modal::{AlFallar, Encargo, Listo, marco},
    piezas::{caja, pie, principal, secundario, segmento, tilde},
    tema::Tema,
    ventana::acercar,
};

#[derive(Default, Deserialize)]
#[serde(default)]
struct Repo {
    name: String,
}
#[derive(Default, Deserialize)]
#[serde(default)]
struct Repos {
    #[serde(deserialize_with = "nulo")]
    repos: Vec<Repo>,
}

/// Lo elegido, comparando en minúscula y guardando el nombre como lo escribe GitHub.
struct Copia {
    solo: HashSet<String>,
    tildados: HashSet<String>,
    ocultos: HashSet<String>,
    nombres: HashMap<String, String>,
}

impl Copia {
    fn new(o: &Ocultos) -> Self {
        let mut nombres = HashMap::new();
        let mut juntar = |v: &[String]| -> HashSet<String> {
            v.iter()
                .map(|r| {
                    nombres.insert(r.to_lowercase(), r.clone());
                    r.to_lowercase()
                })
                .collect()
        };
        Self {
            tildados: juntar(&o.allow),
            ocultos: juntar(&o.repos),
            solo: juntar(&o.only),
            nombres,
        }
    }

    fn se_ve(&self, dueno: &str, repo: &str) -> bool {
        let r = repo.to_lowercase();
        if self.solo.contains(&dueno.to_lowercase()) {
            self.tildados.contains(&r)
        } else {
            !self.ocultos.contains(&r)
        }
    }

    fn poner(&mut self, dueno: &str, repo: &str, si: bool) {
        let r = repo.to_lowercase();
        self.nombres.insert(r.clone(), repo.into());
        let (lista, va) = if self.solo.contains(&dueno.to_lowercase()) {
            (&mut self.tildados, si)
        } else {
            (&mut self.ocultos, !si)
        };
        if va {
            lista.insert(r);
        } else {
            lista.remove(&r);
        }
    }

    /// Al pasar a «solo los tildados» se parte de los repos que hoy tienen PRs y no están ocultos: si no, quedaría vacío de golpe.
    fn modo(&mut self, dueno: &str, solo: bool, con_prs: &HashMap<String, usize>) {
        let d = dueno.to_lowercase();
        if !solo {
            self.solo.remove(&d);
        } else if self.solo.insert(d.clone()) && !self.tildados.iter().any(|r| r.starts_with(&format!("{d}/"))) {
            for r in con_prs.keys().filter(|r| r.to_lowercase().starts_with(&format!("{d}/"))) {
                if !self.ocultos.contains(&r.to_lowercase()) {
                    self.poner(dueno, r, true);
                }
            }
        }
    }

    fn volcar(&self, owners: &[String]) -> Ocultos {
        let nombres = |s: &HashSet<String>| {
            let mut v: Vec<String> = s.iter().map(|r| self.nombres.get(r).unwrap_or(r).clone()).collect();
            v.sort();
            v
        };
        Ocultos {
            owners: owners.to_vec(),
            repos: nombres(&self.ocultos),
            only: nombres(&self.solo),
            allow: nombres(&self.tildados),
        }
    }
}

pub struct ElegirRepos {
    serv: Servidor,
    duenos: Vec<String>,
    dueno: usize,
    antes: Ocultos,
    copia: Copia,
    con_prs: HashMap<String, usize>,
    listas: HashMap<String, Result<Vec<String>, SharedString>>,
    pub buscador: Entity<Campo>,
    foco: FocusHandle,
    ocupado: bool,
    error: Option<SharedString>,
    listo: Listo,
}
impl EventEmitter<Pedir> for ElegirRepos {}

impl ElegirRepos {
    pub fn new(
        serv: Servidor,
        duenos: Vec<String>,
        antes: Ocultos,
        con_prs: HashMap<String, usize>,
        listo: Listo,
        cx: &mut Context<Self>,
    ) -> Self {
        let buscador = cx.new(|cx| Campo::new(tr!("Buscar un repo"), cx));
        cx.subscribe(&buscador, |_, _, _: &Cambio, cx| cx.notify()).detach();
        let mut e = Self {
            serv,
            dueno: 0,
            copia: Copia::new(&antes),
            duenos: duenos.into_iter().filter(|d| !esta(&antes.owners, d)).collect(),
            antes,
            con_prs,
            listas: HashMap::new(),
            buscador,
            foco: cx.focus_handle(),
            ocupado: false,
            error: None,
            listo,
        };
        e.leer(cx);
        e
    }

    fn actual(&self) -> String {
        self.duenos.get(self.dueno).cloned().unwrap_or_default()
    }

    fn leer(&mut self, cx: &mut Context<Self>) {
        let d = self.actual();
        if d.is_empty() || self.listas.get(&d).is_some_and(Result::is_ok) {
            return;
        }
        self.listas.remove(&d);
        let (s, ruta) = (self.serv.clone(), format!("/api/prs/repos?owner={}", codificar(&d)));
        let t = cx.background_executor().spawn(async move { s.leer::<Repos>(&ruta) });
        cx.spawn(async move |this, cx| {
            let r = t.await;
            this.update(cx, |e, cx| {
                let r = r.map(|r| r.repos.into_iter().map(|r| r.name).collect());
                e.listas.insert(d, r.map_err(|e| format!("{e:#}").into()));
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Los de GitHub y los que ya figuran en lo guardado: uno archivado igual se tiene que poder destildar.
    fn visibles(&self, cx: &App) -> Vec<String> {
        let d = self.actual();
        let Some(Ok(base)) = self.listas.get(&d) else { return vec![] };
        let antes = format!("{}/", d.to_lowercase());
        let mut otros: Vec<&String> = self
            .copia
            .nombres
            .iter()
            .filter(|(k, _)| k.starts_with(&antes))
            .map(|x| x.1)
            .filter(|r| !esta(base, r))
            .collect();
        otros.sort();
        let q = self.buscador.read(cx).texto().trim().to_lowercase();
        base.iter()
            .chain(otros)
            .filter(|r| r.to_lowercase().contains(&q))
            .cloned()
            .collect()
    }

    fn guardar(&mut self, cx: &mut Context<Self>) {
        if self.ocupado {
            return;
        }
        (self.ocupado, self.error) = (true, None);
        let cuerpo = json!({"prs": self.copia.volcar(&self.antes.owners)});
        let este = cx.weak_entity();
        let al_fallar: AlFallar = Rc::new(move |motivo, cx| {
            este.update(cx, |e, cx| {
                (e.ocupado, e.error) = (false, Some(motivo));
                cx.notify();
            })
            .is_ok()
        });
        let encargo = Encargo::new(Box::new(move |s| s.pedir::<Value>("PUT", "/api/settings", cuerpo)));
        let listo = self.listo.clone();
        cx.emit(Pedir::new(move |v, window, cx| {
            if let Some(t) = encargo.tomar() {
                v.trabajar(t, listo.clone(), al_fallar.clone(), window, cx);
            }
        }));
        cx.notify();
    }

    fn tecla(&mut self, e: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        match e.keystroke.key.as_str() {
            "escape" => cx.emit(Pedir::new(|v, window, cx| v.cerrar_modal(window, cx))),
            "enter" => self.guardar(cx),
            _ => return,
        }
        cx.stop_propagation();
    }

    fn fila(&self, repo: String, cx: &mut Context<Self>) -> AnyElement {
        let d = self.actual();
        let si = self.copia.se_ve(&d, &repo);
        let prs = self.con_prs.get(&repo).copied().unwrap_or(0);
        let t = cx.global::<Tema>();
        let encima = t.encima;
        div()
            .id(SharedString::from(repo.clone()))
            .w_full()
            .h(med(34.))
            .px_3()
            .flex()
            .items_center()
            .gap_3()
            .rounded_md()
            .cursor_pointer()
            .hover(move |d| d.bg(encima))
            .child(tilde(si, t))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .when(!si, |d| d.text_color(t.apagado))
                    .child(repo.split_once('/').map_or(repo.clone(), |x| x.1.into())),
            )
            .when(prs > 0, |x| {
                let texto = if prs == 1 {
                    tr!("1 PR abierto", "1 open PR").into()
                } else {
                    trf!("{prs} PRs abiertos", "{prs} open PRs")
                };
                x.child(div().flex_none().text_size(med(12.)).text_color(t.apagado).child(texto))
            })
            .on_click(cx.listener(move |e, _, _, cx| {
                e.copia.poner(&d, &repo, !si);
                cx.notify();
            }))
            .into_any_element()
    }
}

impl ElegirRepos {
    fn lista_duenos(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let t = cx.global::<Tema>();
        let (encima, elegido) = (t.encima, t.elegido);
        let duenos = self.duenos.iter().enumerate().map(|(i, d)| {
            let suyo = if self.copia.solo.contains(&d.to_lowercase()) {
                tr!("Solo los tildados")
            } else {
                tr!("Todos menos los ocultos")
            };
            div()
                .id(("dueno", i))
                .px_3()
                .py_2()
                .rounded_md()
                .cursor_pointer()
                .map(|x| {
                    if i == self.dueno {
                        x.bg(elegido)
                    } else {
                        x.hover(move |x| x.bg(encima))
                    }
                })
                .child(div().truncate().child(d.clone()))
                .child(div().truncate().text_size(med(12.)).text_color(t.apagado).child(suyo))
                .on_click(cx.listener(move |e, _, _, cx| {
                    e.dueno = i;
                    e.buscador.update(cx, |b, cx| b.poner(String::new(), cx));
                    e.leer(cx);
                    cx.notify();
                }))
        });
        div()
            .id("duenos")
            .w(med(230.))
            .flex_none()
            .p_2()
            .flex()
            .flex_col()
            .gap_1()
            .overflow_y_scroll()
            .border_r_1()
            .border_color(t.linea)
            .children(duenos)
    }

    fn lista_repos(&self, d: &str, repos: Vec<String>, cx: &Context<Self>) -> AnyElement {
        let t = cx.global::<Tema>();
        match self.listas.get(d) {
            None => div()
                .p_3()
                .text_color(t.apagado)
                .child(tr!("Cargando los repos…"))
                .into_any_element(),
            Some(Err(e)) => div().p_3().text_color(acercar(t.mal, t)).child(e.clone()).into_any_element(),
            Some(Ok(_)) if repos.is_empty() => div()
                .p_3()
                .text_color(t.apagado)
                .child(tr!("Ningún repo coincide."))
                .into_any_element(),
            Some(Ok(_)) => uniform_list(
                "repos",
                repos.len(),
                cx.processor(move |e, r: std::ops::Range<usize>, _, cx| r.map(|i| e.fila(repos[i].clone(), cx)).collect::<Vec<_>>()),
            )
            .size_full()
            .into_any_element(),
        }
    }
}

impl Render for ElegirRepos {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let repos = self.visibles(cx);
        let d = self.actual();
        let solo = self.copia.solo.contains(&d.to_lowercase());
        let vistos = repos.iter().filter(|r| self.copia.se_ve(&d, r)).count();
        let t = cx.global::<Tema>();
        let modo = |id: &'static str, texto: &'static str, va: bool| {
            segmento(id, texto, 0, solo == va, t).on_click(cx.listener(move |e, _, _, cx| {
                let d = e.actual();
                e.copia.modo(&d, va, &e.con_prs);
                cx.notify();
            }))
        };
        let todos = |id: &'static str, texto: &'static str, si: bool| {
            let acento = t.acento;
            div()
                .id(id)
                .flex_none()
                .cursor_pointer()
                .text_color(t.apagado)
                .hover(move |d| d.text_color(acento))
                .child(texto)
                .on_click(cx.listener(move |e, _, _, cx| {
                    let d = e.actual();
                    for r in e.visibles(cx) {
                        e.copia.poner(&d, &r, si);
                    }
                    cx.notify();
                }))
        };
        let lista = self.lista_repos(&d, repos, cx);
        let total = self.visibles(cx).len();
        let duenos = self.lista_duenos(cx);
        let t = cx.global::<Tema>();
        let cuerpo = div().flex().h(med(480.)).border_t_1().border_color(t.linea).child(duenos).child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_3()
                .pt_3()
                .child(
                    div().px_4().child(
                        div()
                            .flex()
                            .h(med(32.))
                            .p(med(2.))
                            .rounded_lg()
                            .border_1()
                            .border_color(t.linea)
                            .child(modo("todos", tr!("Todos menos los ocultos"), false))
                            .child(modo("solo", tr!("Solo los tildados"), true)),
                    ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_4()
                        .px_4()
                        .child(caja(&self.buscador, false, window, cx))
                        .child(todos("tildar", tr!("Tildar todos"), true))
                        .child(todos("destildar", tr!("Destildar todos"), false)),
                )
                .child(div().flex_1().min_h_0().px_2().pb_2().child(lista)),
        );
        let ayuda = if solo {
            tr!("Un repo nuevo no aparece hasta que lo tildes.")
        } else {
            tr!("Un repo nuevo aparece solo.")
        };
        let cuenta = div()
            .flex_none()
            .text_size(med(12.))
            .text_color(t.apagado)
            .child(trf!("Se ven {vistos} de {total}", "Showing {vistos} of {total}"));
        let guardar = principal(
            "guardar",
            if self.ocupado { tr!("Guardando…") } else { tr!("Guardar") },
            self.ocupado,
            t,
        )
        .on_click(cx.listener(|e, _, _, cx| e.guardar(cx)));
        let cancelar = secundario("cancelar", tr!("Cancelar"), t)
            .on_click(cx.listener(|_, _, _, cx| cx.emit(Pedir::new(|v, window, cx| v.cerrar_modal(window, cx)))));
        let botones = div().flex().items_center().gap_3().child(cuenta).child(cancelar).child(guardar);
        let abajo = pie(ayuda, self.error.clone(), acercar(t.mal, t), botones, t);
        marco(tr!("Qué repos se ven").into(), 780., cuerpo.into_any_element(), abajo, t)
            .track_focus(&self.foco)
            .on_key_down(cx.listener(Self::tecla))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cambiar_de_modo_no_vacia_la_bandeja_ni_olvida_lo_oculto() {
        let antes = Ocultos {
            owners: vec!["otra".into()],
            repos: vec!["Acme/Vieja".into()],
            ..Default::default()
        };
        let mut c = Copia::new(&antes);
        let prs = HashMap::from([("Acme/web".to_string(), 2), ("Acme/Vieja".to_string(), 1), ("yo/x".to_string(), 1)]);
        assert!(c.se_ve("Acme", "Acme/web") && !c.se_ve("Acme", "acme/vieja"));
        c.modo("Acme", true, &prs);
        assert!(c.se_ve("Acme", "Acme/web") && !c.se_ve("Acme", "Acme/nueva"));
        c.poner("Acme", "Acme/api", true);
        let o = c.volcar(&antes.owners);
        assert_eq!(o.allow, ["Acme/api", "Acme/web"]);
        assert_eq!((o.owners, o.repos), (vec!["otra".to_string()], vec!["Acme/Vieja".to_string()]));
        c.modo("Acme", false, &prs);
        assert!(c.se_ve("Acme", "Acme/nueva") && !c.se_ve("Acme", "Acme/Vieja"));
    }
}
