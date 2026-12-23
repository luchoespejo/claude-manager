//! Claude Code y el servidor.
use super::*;
use crate::piezas::{Llave, ajuste, chico, llave, subtitulo};

pub(super) const ARRANQUE: &str = "arranque";

#[derive(Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Version {
    installed: String,
    latest: String, // vacía si no hay otra más nueva
    can_update: bool,
}

#[derive(Default)]
pub(super) struct Claude {
    version: Option<Result<Version, String>>,
    actualiza: bool,
}

impl Ventana {
    pub(super) fn leer_claude(&mut self, cx: &mut Context<Self>) {
        let s = self.serv.clone();
        let t = cx.background_executor().spawn(async move { s.leer("/api/claude/version") });
        cx.spawn(async move |this, cx| {
            let r = t.await.map_err(|e| format!("{e:#}"));
            this.update(cx, |v, cx| {
                v.pantalla.claude.version = Some(r);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn ajustes_sistema(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.global::<Tema>();
        let c = &self.pantalla.claude;
        let (detalle, nueva) = match &c.version {
            _ if c.actualiza => ("Actualizando… puede tardar un minuto.".to_string(), None),
            None => ("Consultando la versión…".into(), None),
            Some(Err(e)) => (e.clone(), None),
            Some(Ok(v)) => {
                let tiene = if v.installed.is_empty() {
                    "No se pudo saber qué versión hay.".into()
                } else {
                    format!("Versión {}.", v.installed)
                };
                match (v.can_update, v.latest.is_empty()) {
                    (false, _) => (format!("{tiene} Se actualiza con el mismo instalador que usaste."), None),
                    (true, true) => (format!("{tiene} Es la última."), None),
                    (true, false) => (format!("{tiene} Hay una nueva: {}.", v.latest), Some(v.clone())),
                }
            }
        };
        let actualizar = nueva.map(|n| {
            chico("si-claude", "Actualizar…", t).on_click(cx.listener(move |v, _, window, cx| v.confirmar_claude(&n, window, cx)))
        });
        let arranque = Llave {
            titulo: "Arrancar con la PC",
            detalle: "El servidor queda listo al iniciar tu sesión, y las terminales se reabren solas.".into(),
            si: self.pantalla.arranque,
            activa: true,
            color: t.acento,
        };
        let cambiar = cx.listener(|v, _, _, cx| {
            let cuerpo = json!({"on": !v.pantalla.arranque});
            v.pantalla.arranque = !v.pantalla.arranque;
            cx.notify();
            v.hacer(
                move |s| s.pedir::<Value>("PUT", "/api/autostart", cuerpo),
                |v, _, cx| v.leer_ajustes(cx),
                cx,
            );
        });
        let reiniciar = chico("si-reiniciar", "Reiniciar…", t).on_click(cx.listener(|v, _, window, cx| v.confirmar_reinicio(window, cx)));
        div()
            .flex()
            .flex_col()
            .px_5()
            .child(ajuste("Claude Code", detalle, div().children(actualizar), t))
            .child(subtitulo("Servidor"))
            .child(llave(arranque, &self.pantalla.focos[ARRANQUE], window, t, cambiar))
            .child(ajuste(
                "Reiniciar el servidor",
                "Sirve para que tome una versión nueva. Las terminales se cierran y se reabren, y cada Claude retoma su conversación.",
                reiniciar,
                t,
            ))
            .into_any_element()
    }

    /// Las que se cortarían a mitad de algo, para decirlo antes de aceptar.
    fn ocupadas(&self) -> String {
        let ocupada = |s: &&Sesion| s.alive && ["working", "attention"].contains(&s.state.as_str());
        let v: Vec<String> = self.estado.sessions.iter().filter(ocupada).map(Sesion::titulo).collect();
        match v.as_slice() {
            [] => "Ninguna sesión está trabajando ahora.".into(),
            [una] => format!("«{una}» está en medio de algo y se interrumpe."),
            v => format!("{} sesiones están en medio de algo y se interrumpen: {}.", v.len(), v.join(", ")),
        }
    }

    fn confirmar_reinicio(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let texto = format!("Se cierran todas las terminales y se reabren solas. {}", self.ocupadas());
        let d = cx.new(|cx| Dialogo::confirmar("¿Reiniciar el servidor?", texto, "Reiniciar", cx));
        let hacer = |v: &mut Self, _: String, _: bool, _: &mut Window, cx: &mut Context<Self>| {
            v.hacer(
                |s| s.enviar("POST", "/api/restart", json!({})).map(|_| Value::Null),
                |v, _, cx| v.contar("Reiniciando: la ventana se conecta sola", cx),
                cx,
            );
        };
        self.preguntar(d, Box::new(hacer), window, cx);
    }

    fn confirmar_claude(&mut self, n: &Version, window: &mut Window, cx: &mut Context<Self>) {
        let abiertas = |v: &Self| -> Vec<String> {
            let es = |s: &&Sesion| s.kind == "claude" && s.alive;
            v.estado.sessions.iter().filter(es).map(|s| s.id.clone()).collect()
        };
        let texto = format!(
            "De la {} a la {}. Las sesiones de Claude abiertas ({}) se cierran y se reabren para usarla, cada una en su conversación. {}",
            n.installed,
            n.latest,
            abiertas(self).len(),
            self.ocupadas()
        );
        let d = cx.new(|cx| Dialogo::confirmar("¿Actualizar Claude Code?", texto, "Actualizar", cx));
        let hacer = move |v: &mut Self, _: String, _: bool, _: &mut Window, cx: &mut Context<Self>| {
            v.pantalla.claude.actualiza = true;
            cx.notify();
            let (s, ids) = (v.serv.clone(), abiertas(v));
            let t = cx.background_executor().spawn(async move {
                let n: Version = s.pedir("POST", "/api/claude/update", json!({}))?;
                let reabrir = |id: &&String| s.enviar("POST", &format!("/api/sessions/{id}/restart"), json!({})).is_err();
                anyhow::Ok((n, ids.iter().filter(reabrir).count()))
            });
            cx.spawn(async move |this, cx| {
                let r = t.await;
                this.update(cx, |v, cx| {
                    v.pantalla.claude.actualiza = false;
                    match r {
                        Ok((n, 0)) => v.decir(format!("Claude Code quedó en la versión {}", n.installed), cx),
                        Ok((_, k)) => v.avisar(
                            format!("Claude Code se actualizó, pero {k} sesiones no se reabrieron: reinicialas a mano."),
                            cx,
                        ),
                        Err(e) => v.avisar(format!("No se pudo actualizar Claude Code: {e:#}"), cx),
                    }
                    v.leer_claude(cx);
                })
                .ok();
            })
            .detach();
        };
        self.preguntar(d, Box::new(hacer), window, cx);
    }
}
