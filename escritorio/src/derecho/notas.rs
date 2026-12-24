//! Las notas de un workspace. Se guardan solas, y nada de lo escrito se pierde: ni al cambiar de workspace, ni si el servidor falla,
//! ni porque llegue un estado viejo mientras se escribe.
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

use gpui::{AppContext, Context, Entity, EventEmitter, IntoElement, ParentElement, Render, Styled, Task, Window, div};
use serde_json::json;

use super::Pedir;
use crate::{
    api::{Servidor, Workspace},
    escrito::editor::{Editor, Suceso},
    medida::med,
    tema::Tema,
};

const ESPERA: Duration = Duration::from_millis(600);
const VIEJO: Duration = Duration::from_secs(5); // cuánto puede tardar en llegar un estado leído antes de guardar

pub struct Notas {
    serv: Servidor,
    pub editor: Entity<Editor>,
    workspace: String,
    libreta: Libreta,
    sin_guardar: HashMap<String, String>, // lo que el servidor no aceptó, por workspace
    espera: Option<Task<()>>,
}
impl EventEmitter<Pedir> for Notas {}

/// Qué hacer con las notas que manda el servidor, sin pisar lo que se escribe.
#[derive(Default)]
struct Libreta {
    visto: String, // lo último que se sabe del servidor
    pendiente: bool,
    antes: Option<(String, Instant)>, // lo que había antes de guardar: un estado leído un rato antes lo trae de vuelta
}

impl Libreta {
    fn acepta(&self, llega: &str, ahora: Instant) -> bool {
        let viejo = |(t, cuando): &(String, Instant)| t == llega && ahora.duration_since(*cuando) < VIEJO;
        !self.pendiente && llega != self.visto && !self.antes.as_ref().is_some_and(viejo)
    }

    fn guarda(&mut self, texto: String, ahora: Instant) {
        self.antes = Some((std::mem::replace(&mut self.visto, texto), ahora));
        self.pendiente = false;
    }
}

impl Notas {
    pub fn new(serv: Servidor, cx: &mut Context<Self>) -> Self {
        let editor = cx.new(|cx| Editor::new(tr!("Notas libres del workspace. Se guardan solas."), cx).de_renglones(None));
        cx.subscribe(&editor, |n: &mut Self, _, e: &Suceso, cx| {
            if matches!(e, Suceso::Cambio) {
                n.libreta.pendiente = true;
                n.espera = Some(cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(ESPERA).await;
                    this.update(cx, |n, cx| n.guardar(cx)).ok();
                }));
            }
        })
        .detach();
        Self {
            serv,
            editor,
            workspace: String::new(),
            libreta: Libreta::default(),
            sin_guardar: HashMap::new(),
            espera: None,
        }
    }

    pub fn poner(&mut self, w: &Workspace, cx: &mut Context<Self>) {
        if self.workspace != w.id {
            self.guardar(cx);
            self.workspace = w.id.clone();
            let rescatado = self.sin_guardar.remove(&w.id);
            self.libreta = Libreta {
                visto: w.notes.clone(),
                pendiente: rescatado.is_some(),
                antes: None,
            };
            let texto = rescatado.unwrap_or_else(|| w.notes.clone());
            self.editor.update(cx, |e, cx| e.cargar(texto, cx));
        } else if self.libreta.acepta(&w.notes, Instant::now()) {
            self.libreta.visto = w.notes.clone();
            self.editor.update(cx, |e, cx| e.cargar(w.notes.clone(), cx));
        }
    }

    /// Lo que falta guardar, si hay algo.
    fn sacar(&mut self, cx: &mut Context<Self>) -> Option<(String, String)> {
        self.espera = None;
        if !self.libreta.pendiente {
            return None;
        }
        let texto = self.editor.read(cx).texto().to_string();
        self.libreta.guarda(texto.clone(), Instant::now());
        Some((format!("/api/workspaces/{}", self.workspace), texto))
    }

    pub fn guardar(&mut self, cx: &mut Context<Self>) {
        let Some((ruta, texto)) = self.sacar(cx) else { return };
        let (s, ws, copia) = (self.serv.clone(), self.workspace.clone(), texto.clone());
        let t = cx
            .background_executor()
            .spawn(async move { s.enviar("PATCH", &ruta, json!({ "notes": texto })) });
        cx.spawn(async move |this, cx| {
            let Err(e) = t.await else { return };
            this.update(cx, |n, cx| {
                if n.workspace == ws {
                    n.libreta.pendiente = true; // sigue en la caja; se reintenta con lo próximo que se escriba o al salir
                } else {
                    n.sin_guardar.insert(ws, copia);
                }
                cx.emit(Pedir::new(move |v, _, cx| {
                    v.avisar(
                        trf!("No se pudieron guardar las notas: {e:#}", "Couldn't save the notes: {e:#}"),
                        cx,
                    )
                }));
            })
            .ok();
        })
        .detach();
    }

    /// Al cerrar la ventana no hay después: se espera la respuesta. Devuelve si se pudo.
    pub fn guardar_ya(&mut self, cx: &mut Context<Self>) -> bool {
        let Some((ruta, texto)) = self.sacar(cx) else { return true };
        let bien = self.serv.enviar("PATCH", &ruta, json!({ "notes": texto })).is_ok();
        self.libreta.pendiente = !bien;
        bien
    }
}

impl Render for Notas {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.global::<Tema>();
        div()
            .size_full()
            .px_4()
            .py_3()
            .line_height(gpui::relative(1.55))
            .text_size(med(13.5))
            .text_color(t.texto)
            .child(self.editor.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_estado_viejo_no_pisa_lo_escrito() {
        let ahora = Instant::now();
        let mut l = Libreta {
            visto: "uno".into(),
            ..Default::default()
        };
        assert!(l.acepta("desde el celular", ahora));
        l.pendiente = true;
        assert!(!l.acepta("desde el celular", ahora), "se está escribiendo");
        l.guarda("uno dos".into(), ahora);
        assert!(!l.acepta("uno", ahora), "es de antes de guardar");
        assert!(!l.acepta("uno dos", ahora), "es lo propio");
        assert!(l.acepta("uno", ahora + VIEJO), "alguien lo volvió atrás");
        assert!(l.acepta("otra cosa", ahora));
    }
}
