//! Lo que se ve sin ninguna sesión elegida. A quien recién instala le dice por dónde se empieza, y si le falta Claude Code.
use super::*;
use crate::{
    medida::med,
    piezas::{chico, principal},
};

const INSTALAR: &str = "https://code.claude.com/docs/en/setup";

#[derive(Default, Deserialize)]
#[serde(default)]
struct Programa {
    missing: bool, // un servidor de antes no lo dice: se toma como que está
}

impl Ventana {
    /// Pregunta si está Claude Code. Solo hace falta mientras no hay sesiones: quien ya abrió una lo tiene.
    pub(super) fn buscar_claude(&mut self, cx: &mut Context<Self>) {
        if !self.estado.sessions.is_empty() {
            return;
        }
        let s = self.serv.clone();
        let t = cx
            .background_executor()
            .spawn(async move { s.leer::<Programa>("/api/claude/version") });
        cx.spawn(async move |this, cx| {
            let Ok(p) = t.await else { return };
            this.update(cx, |v, cx| {
                v.sin_claude = p.missing;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn sin_sesion(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.global::<Tema>();
        let medio = div().flex_1().flex().items_center().justify_center().px_5().text_color(t.apagado);
        if !self.estado.sessions.is_empty() {
            return medio
                .child(tr!("Elegí una sesión de la izquierda o creá una con Ctrl+Shift+N"))
                .into_any_element();
        }
        // Avisa pero no impide: la terminal puede encontrarlo aunque el servidor no, porque carga la configuración de la persona.
        let falta = self.sin_claude.then(|| {
            div()
                .flex()
                .flex_col()
                .items_start()
                .gap_3()
                .p_4()
                .rounded_md()
                .border_1()
                .border_color(t.linea)
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(icono("alerta", t.aviso).flex_none().size(med(15.)).mt(med(2.)))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .child(tr!("No encontré Claude Code en esta PC. Instalalo y volvé a esta ventana.")),
                        ),
                )
                .child(
                    chico("pr-instalar", tr!("Cómo instalarlo"), t)
                        .on_click(cx.listener(|v, _, _, cx| v.abrir_en("browser", INSTALAR, cx))),
                )
        });
        let hoja = div()
            .flex()
            .flex_col()
            .items_start()
            .gap_5()
            .max_w(med(420.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .text_size(med(18.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(t.texto)
                            .child(tr!("Empezá tu primera sesión")),
                    )
                    .child(tr!(
                        "Elegís una carpeta y Claude Code se abre ahí. Sigue trabajando aunque cierres esta ventana."
                    ))
                    .child(tr!("Si todavía no iniciaste sesión, Claude te lo pide al abrirse.")),
            )
            .children(falta)
            .child(
                principal("pr-nueva", tr!("Nueva sesión"), false, t)
                    .on_click(cx.listener(|v, _, window, cx| v.abrir_nueva(None, window, cx))),
            );
        medio.child(hoja).into_any_element()
    }
}
