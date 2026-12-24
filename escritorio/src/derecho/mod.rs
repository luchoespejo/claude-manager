//! El panel de la derecha: lo que rodea a la conversación. Git, Archivos y Ficha siguen a la sesión; Notas y Tareas, a su workspace.
mod archivos;
mod cambios;
mod ficha;
mod git;
mod notas;
mod prs;
mod tareas;

use std::{collections::HashMap, rc::Rc, time::Duration};

use gpui::{
    AnyElement, AnyView, AppContext, Context, Div, ElementId, Entity, EventEmitter, FocusHandle, Hsla, InteractiveElement, IntoElement,
    KeyDownEvent, ParentElement, Render, Stateful, StatefulInteractiveElement, Styled, Task, Window, div,
};
use serde::{Deserialize, Serialize};

use self::{archivos::Archivos, cambios::Cambios, ficha::Ficha, git::Repo, notas::Notas, prs::Prs, tareas::Tareas};
use crate::{
    api::{Estado, Servidor, Sesion},
    medida::med,
    menu::Accion,
    piezas::{accion, pestana, sin_nada},
    tema::Tema,
    ventana::{Ventana, cartel},
    visor::Visor,
};

const CADA: Duration = Duration::from_secs(3);

/// Algo que tiene que hacer la ventana: abrir un menú, mostrar un archivo, avisar.
#[derive(Clone)]
pub struct Pedir(pub Accion);

impl Pedir {
    pub fn new(hace: impl Fn(&mut Ventana, &mut Window, &mut Context<Ventana>) + 'static) -> Self {
        Self(Rc::new(hace))
    }
}

#[derive(Clone, Copy, Default, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Pestana {
    #[default]
    #[serde(alias = "jira")] // esa pestaña ya no está: sin esto, haberla dejado abierta haría perder todo lo guardado
    Git,
    Archivos,
    Prs,
    Notas,
    Tareas,
    Ficha,
    Visor,
}

pub struct Derecho {
    serv: Servidor,
    pestana: Pestana,
    visible: bool,
    sesion: Option<String>,
    workspace: String,
    repo: Option<Rc<Repo>>,
    lectura: Option<Task<()>>,
    cambios: Entity<Cambios>,
    archivos: Entity<Archivos>,
    prs: Entity<Prs>,
    notas: Entity<Notas>,
    tareas: Entity<Tareas>,
    ficha: Entity<Ficha>,
    visor: Option<Entity<Visor>>,
    foco: FocusHandle,
    _pulso: Task<()>,
}
impl EventEmitter<Pedir> for Derecho {}

impl Derecho {
    pub fn new(serv: Servidor, pestana: Pestana, borradores: HashMap<String, String>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let cambios = cx.new(|cx| Cambios::new(serv.clone(), borradores, cx));
        let archivos = cx.new(|_| Archivos::new(serv.clone()));
        let prs = cx.new(|_| Prs::new(serv.clone()));
        let notas = cx.new(|cx| Notas::new(serv.clone(), cx));
        let tareas = cx.new(Tareas::new);
        let ficha = cx.new(|_| Ficha::default());
        cx.subscribe(&cambios, |_, _, p: &Pedir, cx| cx.emit(p.clone())).detach();
        cx.subscribe(&archivos, |_, _, p: &Pedir, cx| cx.emit(p.clone())).detach();
        cx.subscribe(&prs, |_, _, p: &Pedir, cx| cx.emit(p.clone())).detach();
        cx.subscribe(&notas, |_, _, p: &Pedir, cx| cx.emit(p.clone())).detach();
        cx.subscribe(&tareas, |_, _, p: &Pedir, cx| cx.emit(p.clone())).detach();
        cx.subscribe(&ficha, |_, _, p: &Pedir, cx| cx.emit(p.clone())).detach();
        // Tras un stage o un commit el estado se vuelve a leer sin esperar el próximo turno.
        cx.subscribe(&cambios, |d, _, _: &cambios::Releer, cx| d.leer(cx)).detach();
        // Solo se le pregunta a git mientras alguien lo está mirando.
        let pulso = cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(CADA).await;
                let vivo = this.update_in(cx, |d, window, cx| {
                    if d.visible && window.is_window_active() {
                        d.leer(cx);
                    }
                });
                if vivo.is_err() {
                    return;
                }
            }
        });
        Self {
            serv,
            pestana,
            visible: false,
            sesion: None,
            workspace: String::new(),
            repo: None,
            lectura: None,
            cambios,
            archivos,
            prs,
            notas,
            tareas,
            ficha,
            visor: None,
            foco: cx.focus_handle(),
            _pulso: pulso,
        }
    }

    /// Con cada estado que llega del servidor, y al elegir otra sesión.
    pub fn poner(&mut self, s: Option<&Sesion>, cuenta: String, e: &Estado, cx: &mut Context<Self>) {
        let otra = self.sesion.as_ref() != s.map(|s| &s.id);
        self.sesion = s.map(|s| s.id.clone());
        // Sin ninguna sesión abierta quedan las notas del workspace que se venía mirando.
        let w = s.map_or(self.workspace.as_str(), |s| s.workspace.as_str());
        let w = e.workspaces.iter().find(|x| x.id == w).or(e.workspaces.first()).cloned();
        if let Some(w) = w {
            self.workspace = w.id.clone();
            let de_claude = s.filter(|s| s.kind == "claude").map(|s| s.id.clone());
            self.notas.update(cx, |n, cx| n.poner(&w, cx));
            self.tareas.update(cx, |t, cx| t.poner(&w, &e.tasks, de_claude, cx));
        }
        if let Some(s) = s {
            self.ficha.update(cx, |f, cx| f.poner(s, cuenta, cx));
            self.archivos.update(cx, |a, cx| a.poner(s, cx));
            self.cambios.update(cx, |c, cx| c.poner(&s.id, &s.cwd, cx));
            self.prs.update(cx, |p, cx| p.poner(&s.id, s.git.is_some(), cx));
            self.mirar(cx);
        }
        if otra {
            (self.repo, self.lectura) = (None, None);
            self.leer(cx);
            cx.notify();
        }
    }

    pub fn mostrar(&mut self, si: bool, cx: &mut Context<Self>) {
        if self.visible == si {
            return;
        }
        self.visible = si;
        self.mirar(cx);
        if si {
            self.leer(cx);
        } else {
            self.notas.update(cx, |n, cx| n.guardar(cx));
        }
    }

    pub fn pestana(&self) -> Pestana {
        self.pestana
    }

    pub fn ir(&mut self, p: Pestana, cx: &mut Context<Self>) {
        self.pestana = p;
        self.leer(cx);
        self.mirar(cx);
        cx.notify();
    }

    /// A GitHub se le pregunta al mirar su pestaña, no cada tres segundos como a git.
    fn mirar(&self, cx: &mut Context<Self>) {
        if self.visible && self.pestana == Pestana::Prs {
            self.prs.update(cx, |p, cx| p.mostrar(cx));
        }
    }

    pub fn foco_tarea(&self, cx: &gpui::App) -> FocusHandle {
        self.tareas.read(cx).campo.read(cx).foco.clone()
    }

    pub fn poner_visor(&mut self, v: Entity<Visor>, cx: &mut Context<Self>) {
        self.visor = Some(v);
        self.ir(Pestana::Visor, cx);
    }

    pub fn borradores(&self, cx: &gpui::App) -> HashMap<String, String> {
        self.cambios.read(cx).borradores()
    }

    /// Antes de cerrar la ventana. Devuelve si quedó todo guardado.
    pub fn guardar_ya(&mut self, cx: &mut Context<Self>) -> bool {
        self.notas.update(cx, |n, cx| n.guardar_ya(cx))
    }

    /// Lee lo que muestra la pestaña que se mira, si depende del disco.
    fn leer(&mut self, cx: &mut Context<Self>) {
        let mira = matches!(self.pestana, Pestana::Git | Pestana::Archivos);
        let Some(id) = self.sesion.clone().filter(|_| self.visible && mira) else {
            return;
        };
        if self.pestana == Pestana::Archivos {
            self.archivos.update(cx, |a, cx| a.leer(cx));
        }
        let s = self.serv.clone();
        let t = cx
            .background_executor()
            .spawn(async move { s.leer::<Repo>(&format!("/api/sessions/{id}/git")) });
        self.lectura = Some(cx.spawn(async move |this, cx| {
            let r = t.await;
            this.update(cx, |d, cx| {
                let r = Rc::new(r.unwrap_or_else(|e| Repo {
                    error: format!("{e:#}"),
                    ..Default::default()
                }));
                if d.repo.as_ref() != Some(&r) {
                    d.archivos.update(cx, |a, cx| a.poner_repo(&r, cx));
                    d.repo = Some(r.clone());
                }
                if d.pestana == Pestana::Git {
                    d.cambios.update(cx, |c, cx| c.poner_repo(r, cx));
                }
            })
            .ok();
        }));
    }
}

impl Render for Derecho {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.global::<Tema>();
        let una = |texto: &'static str, p: Pestana| {
            pestana(texto, self.pestana == p, t).on_click(cx.listener(move |d, _, _, cx| {
                d.ir(p, cx);
                cx.emit(Pedir::new(|v, _, cx| v.guardar_pestana(cx)));
            }))
        };
        let vista = |v: AnyView| v.into_any_element();
        let falta = || sin_nada(tr!("Ninguna sesión elegida"), tr!("Elegí una de la lista de la izquierda."), t).into_any_element();
        let cuerpo: AnyElement = match (self.pestana, &self.sesion) {
            (Pestana::Notas, _) => vista(self.notas.clone().into()),
            (Pestana::Tareas, _) => vista(self.tareas.clone().into()),
            (Pestana::Visor, _) => match &self.visor {
                Some(v) => vista(v.clone().into()),
                None => sin_nada(
                    tr!("Nada abierto"),
                    tr!("Con clic derecho en un archivo, «Ver el archivo en el panel derecho» lo deja acá mientras seguís con la conversación."),
                    t,
                )
                .into_any_element(),
            },
            (_, None) => falta(),
            (Pestana::Git, _) => vista(self.cambios.clone().into()),
            (Pestana::Archivos, _) => vista(self.archivos.clone().into()),
            (Pestana::Prs, _) => vista(self.prs.clone().into()),
            (Pestana::Ficha, _) => vista(self.ficha.clone().into()),
        };
        div()
            .track_focus(&self.foco)
            // Esc devuelve el teclado a la conversación.
            .on_key_down(cx.listener(|_, e: &KeyDownEvent, _, cx| {
                if e.keystroke.key == "escape" {
                    cx.emit(Pedir::new(|v, window, cx| v.volver_al_medio(window, cx)));
                }
            }))
            .size_full()
            .flex()
            .flex_col()
            .text_size(med(13.))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .h(med(40.))
                    .pl_3()
                    .pr_2()
                    .gap_2()
                    .border_b_1()
                    .border_color(t.linea)
                    // Con el panel angosto se cortan las pestañas, nunca el botón de cerrar.
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .items_center()
                            .gap(med(10.))
                            .overflow_hidden()
                            .child(una("Git", Pestana::Git))
                            .child(una(tr!("Archivos"), Pestana::Archivos))
                            .child(una(tr!("PRs del repo"), Pestana::Prs))
                            .child(una(tr!("Notas"), Pestana::Notas))
                            .child(una(tr!("Tareas"), Pestana::Tareas))
                            .child(una(tr!("Ficha"), Pestana::Ficha))
                            .child(una(tr!("Visor"), Pestana::Visor)),
                    )
                    .child(
                        accion("d-ocultar", "cerrar", t.apagado, t)
                            .tooltip(cartel(tr!("Ocultar el panel (Ctrl+Shift+E)")))
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(Pedir::new(|v, window, cx| v.alternar_derecho(window, cx))))),
                    ),
            )
            .child(div().flex_1().min_h_0().child(cuerpo))
    }
}

/// Un renglón de una lista del panel.
fn renglon(id: impl Into<ElementId>, nivel: usize, t: &Tema) -> Stateful<Div> {
    let encima = t.encima;
    div()
        .id(id)
        .w_full()
        .flex()
        .flex_none()
        .items_center()
        .gap_2()
        .h(med(28.))
        .pl(med(8. + 14. * nivel as f32))
        .pr_2()
        .rounded_md()
        .cursor_pointer()
        .hover(move |d| d.bg(encima))
}

fn tinta_letra(letra: &str, t: &Tema) -> Hsla {
    // Acercadas al texto: el ámbar y el verde puros no se leen sobre el tema claro.
    let c = match letra {
        "A" | "U" => t.bien,
        "D" | "C" => t.mal,
        "R" => t.acento,
        _ => t.aviso,
    };
    crate::ventana::acercar(c, t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn una_pestana_que_ya_no_esta_no_rompe_lo_guardado() {
        assert_eq!(serde_json::from_str::<Pestana>(r#""jira""#).unwrap(), Pestana::Git);
    }
}
