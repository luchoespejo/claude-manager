//! Los datos de la sesión. Cada uno se copia con un clic; lo que se le puede hacer está en su menú de siempre.
use gpui::{
    Context, EventEmitter, FontWeight, InteractiveElement, IntoElement, ParentElement, Render, StatefulInteractiveElement, Styled, Window,
    div, prelude::FluentBuilder,
};

use super::Pedir;
use crate::{
    api::Sesion,
    medida::med,
    piezas::accion,
    tema::Tema,
    ventana::{cartel, corta, texto_estado},
};

#[derive(Default)]
pub struct Ficha {
    sesion: Sesion,
    cuenta: String,
}
impl EventEmitter<Pedir> for Ficha {}

fn esfuerzo(e: &str) -> &str {
    match e {
        "low" => tr!("bajo"),
        "medium" => tr!("medio"),
        "high" => tr!("alto"),
        "xhigh" => tr!("muy alto"),
        "max" => tr!("máximo"),
        otro => otro,
    }
}

impl Ficha {
    pub fn poner(&mut self, s: &Sesion, cuenta: String, cx: &mut Context<Self>) {
        (self.sesion, self.cuenta) = (s.clone(), cuenta);
        cx.notify();
    }

    /// Siempre los mismos renglones: el que no tiene dato lleva una raya.
    fn datos(&self) -> Vec<(&'static str, String)> {
        let s = &self.sesion;
        let claude = s.kind == "claude";
        let estado = match (texto_estado(s), s.detail.as_str()) {
            ("", "") => tr!("quieta").into(),
            ("", d) => d.to_string(),
            (e, "") => e.to_string(),
            (e, d) => format!("{e}: {d}"),
        };
        let agentes = s.agents.iter().map(|a| if a.tipo.is_empty() { tr!("agente") } else { &a.tipo });
        let informado = s.status.as_ref().map(|l| l.model.clone()).filter(|m| !m.is_empty());
        let modelo = match informado {
            Some(m) => m,
            None if !s.model.is_empty() => s.model.clone(),
            None if claude => tr!("el de la cuenta").into(),
            None => String::new(),
        };
        let git = s.git.as_ref();
        vec![
            (tr!("Estado"), estado),
            (tr!("Cuenta"), self.cuenta.clone()),
            (tr!("Tipo"), if claude { "Claude" } else { "Terminal" }.into()),
            (tr!("Modelo"), modelo),
            (tr!("Esfuerzo"), esfuerzo(&s.effort).into()),
            (
                tr!("Contexto"),
                s.status
                    .as_ref()
                    .and_then(|l| l.context)
                    .map(|c| trf!("{c:.0}% usado", "{c:.0}% used"))
                    .unwrap_or_default(),
            ),
            (tr!("Agentes"), agentes.collect::<Vec<_>>().join(", ")),
            (tr!("Carpeta"), s.cwd.clone()),
            (tr!("Rama"), git.map(|g| g.branch.clone()).unwrap_or_default()),
            (tr!("Tarjeta"), s.jira.as_ref().map(|j| j.key.clone()).unwrap_or_default()),
            (tr!("Conversación"), s.claude_session.clone()),
            ("Id", s.id.clone()),
        ]
    }
}

impl Render for Ficha {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.global::<Tema>();
        let encima = t.encima;
        let filas = self.datos().into_iter().enumerate().map(|(i, (rotulo, valor))| {
            let hay = !valor.is_empty();
            let visto = match rotulo {
                _ if !hay => "—".to_string(),
                _ if rotulo == tr!("Carpeta") => corta(&valor),
                _ => valor.clone(),
            };
            div()
                .id(i)
                .flex()
                .flex_none()
                .gap_3()
                .px_2()
                .py(med(5.))
                .rounded_md()
                .child(div().w(med(92.)).flex_none().text_color(t.apagado).child(rotulo))
                .child(div().flex_1().min_w_0().when(!hay, |d| d.text_color(t.tenue)).child(visto))
                .when(hay, |d| {
                    d.cursor_pointer()
                        .hover(move |d| d.bg(encima))
                        .tooltip(cartel(tr!("Copiar")))
                        .on_click(cx.listener(move |_, _, _, cx| {
                            let x = valor.clone();
                            cx.emit(Pedir::new(move |v, _, cx| v.copiar(&x, cx)));
                        }))
                })
        });
        let id = self.sesion.id.clone();
        div()
            .id("ficha")
            .size_full()
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .px_1()
            .pb_3()
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .h(med(44.))
                    .px_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(med(14.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.sesion.titulo()),
                    )
                    .child(
                        accion("ficha-menu", "puntos", t.apagado, t)
                            .tooltip(cartel(tr!("Renombrar, reiniciar, cerrar…")))
                            .on_click(cx.listener(move |_, e: &gpui::ClickEvent, _, cx| {
                                let (id, donde) = (id.clone(), e.position());
                                cx.emit(Pedir::new(move |v, window, cx| v.menu_sesion(&id, donde, window, cx)));
                            })),
                    ),
            )
            .children(filas)
    }
}
