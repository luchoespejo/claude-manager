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
            _ if c.actualiza => (tr!("Actualizando… puede tardar un minuto.").to_string(), None),
            None => (tr!("Consultando la versión…").into(), None),
            Some(Err(e)) => (e.clone(), None),
            Some(Ok(v)) => {
                let tiene = if v.installed.is_empty() {
                    tr!("No se pudo saber qué versión hay.").into()
                } else {
                    trf!("Versión {}.", "Version {}.", v.installed)
                };
                match (v.can_update, v.latest.is_empty()) {
                    (false, _) => (
                        trf!(
                            "{tiene} Se actualiza con el mismo instalador que usaste.",
                            "{tiene} Update it with the same installer you used."
                        ),
                        None,
                    ),
                    (true, true) => (trf!("{tiene} Es la última.", "{tiene} It's the latest."), None),
                    (true, false) => (
                        trf!("{tiene} Hay una nueva: {}.", "{tiene} There's a new one: {}.", v.latest),
                        Some(v.clone()),
                    ),
                }
            }
        };
        let actualizar = nueva.map(|n| {
            chico("si-claude", tr!("Actualizar…"), t).on_click(cx.listener(move |v, _, window, cx| v.confirmar_claude(&n, window, cx)))
        });
        let arranque = Llave {
            titulo: tr!("Arrancar con la PC"),
            detalle: tr!("El servidor queda listo al iniciar tu sesión, y las terminales se reabren solas.").into(),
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
        let reiniciar =
            chico("si-reiniciar", tr!("Reiniciar…"), t).on_click(cx.listener(|v, _, window, cx| v.confirmar_reinicio(window, cx)));
        div()
            .flex()
            .flex_col()
            .px_5()
            .child(ajuste("Claude Code", detalle, div().children(actualizar), t))
            .child(subtitulo(tr!("Servidor")))
            .child(llave(arranque, &self.pantalla.focos[ARRANQUE], window, t, cambiar))
            .child(ajuste(
                tr!("Reiniciar el servidor"),
                tr!("Sirve para que tome una versión nueva. Las terminales se cierran y se reabren, y cada Claude retoma su conversación."),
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
            [] => tr!("Ninguna sesión está trabajando ahora.").into(),
            [una] => trf!(
                "«{una}» está en medio de algo y se interrumpe.",
                "“{una}” is in the middle of something and will be interrupted."
            ),
            v => trf!(
                "{} sesiones están en medio de algo y se interrumpen: {}.",
                "{} sessions are in the middle of something and will be interrupted: {}.",
                v.len(),
                v.join(", ")
            ),
        }
    }

    fn confirmar_reinicio(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let texto = trf!(
            "Se cierran todas las terminales y se reabren solas. {}",
            "All terminals close and reopen on their own. {}",
            self.ocupadas()
        );
        let d = cx.new(|cx| Dialogo::confirmar(tr!("¿Reiniciar el servidor?"), texto, tr!("Reiniciar"), cx));
        let hacer = |v: &mut Self, _: String, _: bool, _: &mut Window, cx: &mut Context<Self>| {
            v.hacer(
                |s| s.enviar("POST", "/api/restart", json!({})).map(|_| Value::Null),
                |v, _, cx| v.contar(tr!("Reiniciando: la ventana se conecta sola"), cx),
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
        let texto = trf!(
            "De la {} a la {}. Las sesiones de Claude abiertas ({}) se cierran y se reabren para usarla, cada una en su conversación. {}",
            "From {} to {}. Open Claude sessions ({}) close and reopen to use it, each in its own conversation. {}",
            n.installed,
            n.latest,
            abiertas(self).len(),
            self.ocupadas()
        );
        let d = cx.new(|cx| Dialogo::confirmar(tr!("¿Actualizar Claude Code?"), texto, tr!("Actualizar"), cx));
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
                        Ok((n, 0)) => v.decir(
                            trf!(
                                "Claude Code quedó en la versión {}",
                                "Claude Code is now on version {}",
                                n.installed
                            ),
                            cx,
                        ),
                        Ok((_, k)) => v.avisar(
                            trf!(
                                "Claude Code se actualizó, pero {k} sesiones no se reabrieron: reinicialas a mano.",
                                "Claude Code was updated, but {k} sessions didn't reopen: restart them by hand."
                            ),
                            cx,
                        ),
                        Err(e) => v.avisar(
                            trf!("No se pudo actualizar Claude Code: {e:#}", "Couldn't update Claude Code: {e:#}"),
                            cx,
                        ),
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
