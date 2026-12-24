//! Cuándo avisar y por dónde.
use super::*;
use crate::piezas::{Llave, ajuste, chico, llave, subtitulo};

/// Clave en el servidor, título y detalle.
pub(super) const LLAVES: [(&str, &str, &str); 7] = [
    ("onDone", "Cuando una sesión termina", ""),
    (
        "onAttention",
        "Cuando una sesión te necesita",
        "Un permiso, una pregunta o un diálogo esperando.",
    ),
    ("onError", "Cuando una sesión falla", ""),
    ("native", "Notificación del escritorio", ""),
    ("onlyUnfocused", "Solo si no estás mirando la ventana", ""),
    ("phone", "Avisar al celular", ""),
    ("phoneDetail", "Decir qué sesión y qué pasó", "Apagado, llega un aviso genérico."),
];

impl Ventana {
    pub(super) fn ajustes_avisos(&self, d: &Datos, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.global::<Tema>();
        let si = |k: &str| d.alerts.get(k).is_some_and(|v| v == true);
        let texto = |k: &str| d.alerts.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
        let (servidor, canal) = (texto("ntfyServer"), texto("ntfyTopic"));
        let una = |i: usize| {
            let (clave, titulo, detalle) = LLAVES[i];
            let l = Llave {
                titulo: tr!(titulo),
                detalle: tr!(detalle).into(),
                si: si(clave),
                activa: match clave {
                    "onlyUnfocused" => si("native"),
                    "phone" => !canal.is_empty(),
                    "phoneDetail" => si("phone"),
                    _ => true,
                },
                color: t.acento,
            };
            let cambiar = cx.listener(move |v, _, _, cx| v.poner_aviso(clave, cx));
            llave(l, &self.pantalla.focos[clave], window, t, cambiar)
        };
        let que_canal = if canal.is_empty() {
            tr!("Instalá la app ntfy en el celular, suscribite a un canal con un nombre difícil de adivinar y ponelo acá.").to_string()
        } else {
            trf!(
                "{canal}, en {}. Quien sepa el nombre ve los avisos.",
                "{canal}, on {}. Anyone who knows the name can see the alerts.",
                servidor.trim_start_matches("https://")
            )
        };
        let probar = (!canal.is_empty()).then(|| {
            chico("av-probar", tr!("Probar"), t).on_click(cx.listener(|v, _, _, cx| {
                v.hacer(
                    |s| s.enviar("POST", "/api/test-phone", json!({})).map(|_| Value::Null),
                    |v, _, cx| v.contar(tr!("Aviso de prueba enviado"), cx),
                    cx,
                )
            }))
        });
        let (servidor, tema) = (servidor.clone(), canal.clone());
        let cambiar = chico("av-canal", if canal.is_empty() { tr!("Elegir…") } else { tr!("Cambiar…") }, t)
            .on_click(cx.listener(move |v, _, window, cx| v.cambiar_canal(&servidor, &tema, window, cx)));
        div()
            .flex()
            .flex_col()
            .px_5()
            .children((0..3).map(una))
            .child(subtitulo(tr!("En esta PC")))
            .children((3..5).map(una))
            .child(subtitulo(tr!("En el celular")))
            .child(ajuste(
                tr!("Canal de ntfy"),
                que_canal,
                div().flex().gap_2().children(probar).child(cambiar),
                t,
            ))
            .children((5..7).map(una))
            .into_any_element()
    }

    fn poner_aviso(&mut self, clave: &'static str, cx: &mut Context<Self>) {
        let Some(Ok(d)) = &mut self.pantalla.datos else { return };
        let si = !d.alerts.get(clave).is_some_and(|v| v == true);
        d.alerts.insert(clave.into(), si.into());
        self.ajustes.alerts = serde_json::from_value(d.alerts.clone().into()).unwrap_or_default(); // los de esta ventana cambian ya
        cx.notify();
        let cuerpo = json!({"alerts": {clave: si}});
        let volver = cx.weak_entity();
        // Si no se pudo, la llave vuelve a como está en el servidor.
        let si_falla = move |cx: &mut Context<Self>| {
            cx.defer(move |cx| {
                volver.update(cx, |v, cx| v.leer_ajustes(cx)).ok();
            })
        };
        self.pedir_o("PUT", "/api/settings".into(), cuerpo, si_falla, cx);
    }

    fn cambiar_canal(&mut self, servidor: &str, canal: &str, window: &mut Window, cx: &mut Context<Self>) {
        let tenia = !canal.is_empty();
        let armar = move |f: &Formulario, cx: &App| -> Result<Trabajo, SharedString> {
            let (servidor, canal) = (f.valor("servidor", cx), f.valor("canal", cx));
            let mut avisos = json!({"ntfyServer": servidor, "ntfyTopic": canal});
            if canal.is_empty() || !tenia {
                avisos["phone"] = (!canal.is_empty()).into(); // quien pone un canal quiere los avisos; sin canal no hay a dónde
            }
            Ok(Box::new(move |s| {
                s.pedir::<Value>("PUT", "/api/settings", json!({"alerts": avisos}))
            }))
        };
        let f = cx.new(|cx| {
            Formulario::new(tr!("Canal de ntfy"), tr!("Guardar"), armar, Self::al_guardar(tr!("Canal guardado")), cx)
                .texto(tr!("Es el mismo nombre al que te suscribís en la app ntfy del celular. Que sea largo y difícil de adivinar: no tiene otra clave."))
                .campo("canal", tr!("Canal"), tr!("avisos-8f3k2q…"), canal, cx)
                .campo("servidor", tr!("Servidor"), "https://ntfy.sh", if servidor.is_empty() { "https://ntfy.sh" } else { servidor }, cx)
        });
        self.abrir_formulario(f, window, cx);
    }
}
