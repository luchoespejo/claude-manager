//! Lo que claude espera que le contesten: un permiso o una pregunta con opciones. Va fijo encima de la caja, así no se pierde al
//! correr la conversación. Nunca toma el foco solo: quien está escribiendo no tiene que aprobar un comando sin querer.
use gpui::{
    AnyElement, Context, Div, FontWeight, InteractiveElement, IntoElement, ParentElement, Pixels, StatefulInteractiveElement, Styled,
    Window, div, prelude::FluentBuilder,
};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::{
    Chat,
    dibujo::columna,
    herramienta::{Tono, pedido, recortar},
    reductor::reglas_de_proyecto,
};
use crate::{
    api::Permiso,
    medida::med,
    piezas::{self, principal, secundario},
    tema::Tema,
    ventana::{cartel, icono},
};

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Pregunta {
    question: String,
    options: Vec<Opcion>,
    multi_select: bool,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Opcion {
    label: String,
    description: String,
}

fn preguntas(p: &Permiso) -> Vec<Pregunta> {
    serde_json::from_value(p.input["questions"].clone()).unwrap_or_default()
}

fn titulo(herramienta: &str) -> String {
    match herramienta {
        "Bash" => tr!("Claude quiere ejecutar un comando").into(),
        "Edit" | "MultiEdit" => tr!("Claude quiere editar un archivo").into(),
        "Write" => tr!("Claude quiere escribir un archivo").into(),
        "NotebookEdit" => tr!("Claude quiere editar un notebook").into(),
        "WebFetch" => tr!("Claude quiere abrir una página").into(),
        "AskUserQuestion" => tr!("Claude te pregunta").into(),
        otra => trf!("Claude pide usar {otra}", "Claude wants to use {otra}"),
    }
}

impl Chat {
    fn contestar(&mut self, id: &str, cuerpo: Value, cx: &mut Context<Self>) {
        if !self.contestando.insert(id.to_string()) {
            return; // ya va una respuesta en camino
        }
        let (s, id) = (self.serv.clone(), id.to_string());
        let ruta = format!("/api/permissions/{id}");
        let t = cx.background_executor().spawn(async move { s.enviar("POST", &ruta, cuerpo) });
        cx.spawn(async move |this, cx| {
            let r = t.await;
            this.update(cx, |c, cx| {
                c.contestando.remove(&id);
                match r {
                    Ok(()) => {
                        c.pedidos.retain(|p| p.id != id);
                        c.rearmar(cx);
                    }
                    Err(e) => c.fallo(trf!("No se pudo contestar: {e:#}", "Couldn't answer: {e:#}"), cx),
                }
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    /// Ctrl+Enter: aprueba lo que se ve primero. Una pregunta no se contesta así, hay que elegir.
    pub(super) fn permitir_primero(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(p) = self.pedidos.first().filter(|p| p.tool != "AskUserQuestion") else {
            return false;
        };
        let id = p.id.clone();
        self.contestar(&id, json!({"decision": "allow"}), cx);
        true
    }

    pub(super) fn permisos(&self, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.pedidos.is_empty() {
            return None;
        }
        // Corre lo que se pide y no los botones: tienen que estar siempre a la vista.
        let alto = window.viewport_size().height;
        let tarjetas: Vec<_> = self
            .pedidos
            .iter()
            .enumerate()
            .map(|(i, p)| self.tarjeta(i, p, alto * 0.38, cx))
            .collect();
        let lista = div()
            .id("permisos")
            .max_h(alto * 0.6)
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_2()
            .children(tarjetas);
        Some(columna(cx).flex_none().pb_2().child(lista).into_any_element())
    }

    fn tarjeta(&self, i: usize, p: &Permiso, alto: Pixels, cx: &Context<Self>) -> impl IntoElement + use<> {
        let t = cx.global::<Tema>();
        let ocupado = self.contestando.contains(&p.id);
        let es_pregunta = p.tool == "AskUserQuestion";
        let cabeza = div()
            .flex()
            .items_center()
            .gap_2()
            .font_weight(FontWeight::SEMIBOLD)
            .child(icono(if es_pregunta { "charla" } else { "escudo" }, t.aviso).size(med(16.)))
            .child(titulo(&p.tool));
        let cuerpo = if es_pregunta { self.pregunta(p, cx) } else { detalle(p, t) };
        let id = p.id.clone();
        let negar = secundario("negar", if es_pregunta { tr!("No responder") } else { tr!("Denegar") }, t)
            .w(med(120.))
            .on_click(cx.listener(move |c, _, _, cx| c.contestar(&id, json!({"decision": "deny"}), cx)));
        let id = p.id.clone();
        let botones = if es_pregunta {
            let respuestas = self.elegidas(p);
            let faltan = respuestas.is_none();
            let mandar = principal("responder", tr!("Responder"), ocupado || faltan, t).when(!faltan, |d| {
                d.on_click(cx.listener(move |c, _, _, cx| {
                    c.contestar(&id, json!({"decision": "allow", "answers": respuestas}), cx);
                }))
            });
            div().child(mandar).child(negar)
        } else {
            let permitir = principal("permitir", tr!("Permitir"), ocupado, t)
                .when(i == 0, |d| d.tooltip(cartel(tr!("Permitir (Ctrl+Enter)"))))
                .on_click(cx.listener(move |c, _, _, cx| c.contestar(&id, json!({"decision": "allow"}), cx)));
            let reglas = reglas_de_proyecto(&p.project);
            let siempre = reglas.first().map(|r| {
                let id = p.id.clone();
                let explica = trf!(
                    "Agrega {} a .claude/settings.local.json del proyecto: no vuelve a preguntar",
                    "Adds {} to the project's .claude/settings.local.json: it won't ask again",
                    reglas.join(", ")
                );
                secundario("siempre", tr!("Siempre en este proyecto"), t)
                    .w_auto()
                    .max_w(med(420.))
                    .flex_shrink(1.)
                    .min_w_0()
                    .px_3()
                    .gap_2()
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .font_family(t.fuente.family.clone())
                            .text_size(med(12.))
                            .text_color(t.apagado)
                            .child(r.clone()),
                    )
                    .tooltip(cartel(explica))
                    .on_click(cx.listener(move |c, _, _, cx| c.contestar(&id, json!({"decision": "allow", "always": true}), cx)))
            });
            div().child(permitir).children(siempre).child(div().flex_1()).child(negar)
        };
        div()
            .id(("pedido", i))
            .flex_none()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .rounded_lg()
            .border_1()
            .border_color(t.aviso)
            .child(cabeza)
            .child(div().id("cuerpo").max_h(alto).overflow_y_scroll().child(cuerpo))
            .child(botones.flex().items_center().gap_2())
    }

    /// Las respuestas como las espera claude, o None si falta alguna.
    fn elegidas(&self, p: &Permiso) -> Option<Map<String, Value>> {
        let v = preguntas(p);
        let una = |(i, q): (usize, &Pregunta)| {
            let r = self.respuestas.get(&(p.id.clone(), i)).filter(|r| !r.is_empty())?;
            Some((q.question.clone(), json!(r.join(", "))))
        };
        (!v.is_empty()).then(|| v.iter().enumerate().map(una).collect()).flatten()
    }

    fn elegir(&mut self, id: String, i: usize, opcion: String, varias: bool, cx: &mut Context<Self>) {
        let r = self.respuestas.entry((id, i)).or_default();
        match r.iter().position(|x| *x == opcion) {
            Some(j) if varias => drop(r.remove(j)),
            _ if varias => r.push(opcion),
            _ => *r = vec![opcion],
        }
        cx.notify();
    }

    fn pregunta(&self, p: &Permiso, cx: &Context<Self>) -> Div {
        let t = cx.global::<Tema>();
        let (encima, elegido) = (t.encima, t.elegido);
        let cada = preguntas(p).into_iter().enumerate().map(|(i, q)| {
            let varias = q.multi_select;
            let elegidas = self.respuestas.get(&(p.id.clone(), i));
            let opciones = q.options.into_iter().enumerate().map(|(j, o)| {
                let si = elegidas.is_some_and(|r| r.contains(&o.label));
                // Redondo si se elige una sola, cuadrado si se pueden varias: la forma ya lo dice.
                let marca = div()
                    .mt(med(3.))
                    .size(med(14.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .border_1()
                    .border_color(if si { t.acento } else { t.apagado })
                    .map(|d| if varias { d.rounded(med(3.)) } else { d.rounded_full() })
                    .when(si, |d| d.child(div().size(med(6.)).rounded_full().bg(t.acento)));
                let (id, label) = (p.id.clone(), o.label.clone());
                div()
                    .id(("opcion", i * 100 + j))
                    .flex()
                    .gap_3()
                    .px_3()
                    .py_2()
                    .rounded_md()
                    .cursor_pointer()
                    .map(|d| if si { d.bg(elegido) } else { d.hover(move |d| d.bg(encima)) })
                    .child(marca)
                    .child(div().flex_1().min_w_0().child(o.label).when(!o.description.is_empty(), |d| {
                        d.child(div().text_size(med(12.)).text_color(t.apagado).child(o.description))
                    }))
                    .on_click(cx.listener(move |c, _, _, cx| c.elegir(id.clone(), i, label.clone(), varias, cx)))
            });
            let opciones: Vec<_> = opciones.collect();
            div()
                .flex()
                .flex_col()
                .child(div().pb_1().child(q.question))
                .when(varias, |d| {
                    d.child(
                        div()
                            .text_size(med(12.))
                            .text_color(t.apagado)
                            .child(tr!("Podés elegir más de una")),
                    )
                })
                .children(opciones)
        });
        div().flex().flex_col().gap_4().children(cada)
    }
}

/// Qué quiere hacer. Se corta si es larguísimo: entero está en la conversación, en la herramienta que lo pidió.
fn detalle(p: &Permiso, t: &Tema) -> Div {
    let partes = pedido(&p.tool, &p.input).into_iter().map(|(tono, texto)| {
        let fondo = match tono {
            Tono::Menos => t.mal.opacity(0.12),
            Tono::Mas => t.bien.opacity(0.12),
            _ => t.encima,
        };
        let visto = match recortar(&texto) {
            Some(c) => trf!(
                "{c}\n… sigue: desplegá la herramienta en la conversación para verlo entero",
                "{c}\n… continues: expand the tool in the conversation to see it all"
            ),
            None => texto,
        };
        div().px_3().py_2().bg(fondo).child(visto)
    });
    let archivo = p.input["file_path"]
        .as_str()
        .map(|r| piezas::dato("lapiz", crate::ventana::corta(r), t));
    let motivo = p.input["description"]
        .as_str()
        .map(|d| div().text_color(t.apagado).child(d.to_string()));
    div().flex().flex_col().gap_2().children(motivo).children(archivo).child(
        div()
            .id("pedido")
            .max_h(med(180.))
            .overflow_y_scroll()
            .rounded_md()
            .font_family(t.fuente.family.clone())
            .text_size(med(12.5))
            .children(partes),
    )
}
