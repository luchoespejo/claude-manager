//! Con qué se transcribe el dictado, el de acá y el del celular.
use super::*;
use crate::{
    medida::med,
    menu::Item,
    piezas::{Llave, ajuste, barra, chico, desplegable, llave, segmento, subtitulo},
};

pub(super) const RESPALDO: &str = "voz-respaldo";
const IDIOMAS: [(&str, &str); 4] = [("es", "Español"), ("en", "Inglés"), ("pt", "Portugués"), ("auto", "Detectarlo")];
const DE_GROQ: [(&str, &str); 2] = [
    ("whisper-large-v3-turbo", "Turbo, el más rápido"),
    ("whisper-large-v3", "Large v3, el más preciso"),
];

/// Lo elegido. Va con los ajustes del servidor.
#[derive(Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Voz {
    provider: String,
    model: String,
    lang: String,
    fallback: bool,
    groq_model: String,
}

#[derive(Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Modelo {
    id: String,
    label: String,
    note: String,
    size: u64,
    on_disk: u64,
    downloaded: bool,
    downloading: bool,
    error: String,
}

/// Lo que hay en la PC del servidor.
#[derive(Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Equipo {
    local: bool,
    has_groq_key: bool,
    #[serde(deserialize_with = "nulo")]
    models: Vec<Modelo>,
}

fn pesa(n: u64) -> String {
    match n {
        0 => String::new(),
        n if n >= 1_000_000_000 => format!("{} GB", crate::idioma::decimal(n as f64 / 1e9, 1)),
        n => format!("{} MB", n / 1_000_000),
    }
}

/// Qué falta para que ande lo elegido.
fn falta(v: &Voz, e: &Equipo) -> Option<&'static str> {
    let modelo = e.models.iter().any(|m| m.id == v.model && m.downloaded);
    match v.provider.as_str() {
        "groq" if !e.has_groq_key => Some(tr!("Falta la clave de Groq: sin ella no se puede dictar.")),
        "groq" => None,
        _ if !e.local => Some(tr!("En esta PC falta whisper-local: elegí Groq para poder dictar.")),
        _ if !modelo => Some(tr!("El modelo elegido no está descargado: bajalo o usá otro.")),
        _ => None,
    }
}

impl Ventana {
    /// Mientras baja un modelo se vuelve a preguntar, hasta que termina o se deja de mirar.
    pub(super) fn leer_voz(&mut self, cx: &mut Context<Self>) {
        let s = self.serv.clone();
        self.pantalla.lee_voz = Some(cx.spawn(async move |this, cx| {
            loop {
                let s = s.clone();
                let r = cx.background_executor().spawn(async move { s.leer::<Equipo>("/api/voz") }).await;
                let sigue = this.update(cx, |v, cx| {
                    let baja = r.as_ref().is_ok_and(|e| e.models.iter().any(|m| m.downloading));
                    v.pantalla.voz = Some(r.map_err(|e| format!("{e:#}")));
                    cx.notify();
                    baja && v.centro == Centro::Ajustes && v.pantalla.seccion == Seccion::Voz
                });
                if !sigue.unwrap_or(false) {
                    return;
                }
                cx.background_executor().timer(Duration::from_millis(1500)).await;
            }
        }));
    }

    fn poner_voz(&mut self, clave: &'static str, valor: Value, cx: &mut Context<Self>) {
        let cuerpo = json!({"voice": {clave: valor}});
        self.hacer(
            move |s| s.pedir::<Value>("PUT", "/api/settings", cuerpo),
            |v, _, cx| v.leer_ajustes(cx),
            cx,
        );
    }

    /// Un desplegable con sus opciones: lo elegido se guarda en `clave`.
    fn opciones_voz(
        &self,
        clave: &'static str,
        titulo: &'static str,
        opciones: &'static [(&'static str, &'static str)],
        actual: &str,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let t = cx.global::<Tema>();
        let valor = opciones
            .iter()
            .find(|o| o.0 == actual)
            .map_or(actual.to_string(), |o| tr!(o.1).into());
        let actual = actual.to_string();
        desplegable(clave, "", valor, t).on_click(cx.listener(move |v, e: &gpui::ClickEvent, window, cx| {
            let items = opciones
                .iter()
                .map(|(k, n)| {
                    let poner = move |v: &mut Self, _: &mut Window, cx: &mut Context<Self>| v.poner_voz(clave, json!(k), cx);
                    Item::new(tr!(n), poner).marcado(actual == *k)
                })
                .collect();
            v.abrir_menu(titulo.into(), items, e.position(), window, cx);
        }))
    }

    pub(super) fn ajustes_voz(&self, d: &Datos, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.global::<Tema>();
        let e = match &self.pantalla.voz {
            None => return vacia(tr!("Mirando qué hay para transcribir…"), t),
            Some(Err(e)) => return falla(e.clone(), t).into_any_element(),
            Some(Ok(e)) => e,
        };
        let v = &d.voice;
        let groq = v.provider == "groq";
        let dos = [("local", tr!("En esta PC"), !groq), ("groq", "Groq", groq)]
            .map(|(k, n, si)| segmento(k, n, 0, si, t).on_click(cx.listener(move |v, _, _, cx| v.poner_voz("provider", json!(k), cx))));
        let dos = div()
            .flex()
            .w(med(220.))
            .h(med(32.))
            .p(med(2.))
            .rounded_lg()
            .border_1()
            .border_color(t.linea)
            .children(dos);
        let clave = div()
            .flex()
            .gap_2()
            .when(e.has_groq_key, |d| {
                d.child(chico("v-sin", tr!("Borrar…"), t).on_click(cx.listener(|v, _, window, cx| v.borrar_clave_groq(window, cx))))
            })
            .child(
                chico("v-clave", if e.has_groq_key { tr!("Cambiar…") } else { tr!("Cargar…") }, t)
                    .on_click(cx.listener(|v, _, window, cx| v.cargar_clave_groq(window, cx))),
            );
        let respaldo = Llave {
            titulo: tr!("Si Groq falla, usar el modelo de esta PC"),
            detalle: tr!("Sin conexión o con la clave vencida, se transcribe igual.").into(),
            si: v.fallback,
            activa: groq && e.local,
            color: t.acento,
        };
        let si = v.fallback;
        let cambiar = cx.listener(move |v, _, _, cx| v.poner_voz("fallback", json!(!si), cx));
        div()
            .flex()
            .flex_col()
            .px_5()
            .child(ajuste(
                tr!("Con qué transcribir"),
                if groq {
                    tr!("El audio sale de tu PC hacia Groq. Contesta en alrededor de un segundo.")
                } else {
                    tr!("El audio no sale de tu PC. Tarda más, porque lo hace el procesador.")
                },
                dos,
                t,
            ))
            .children(falta(v, e).map(|f| div().py_2().text_color(t.aviso).child(f)))
            .child(ajuste(
                tr!("Idioma"),
                tr!("Decirlo de antemano mejora la precisión."),
                self.opciones_voz("lang", tr!("Idioma del dictado"), &IDIOMAS, &v.lang, cx),
                t,
            ))
            .child(subtitulo("Groq"))
            .child(ajuste(
                tr!("Clave"),
                if e.has_groq_key {
                    tr!("Hay una guardada en tu PC. No se vuelve a mostrar.")
                } else {
                    tr!("Se crea en console.groq.com, en API Keys. Se guarda solo en tu PC.")
                },
                clave,
                t,
            ))
            .child(ajuste(
                tr!("Modelo"),
                "",
                self.opciones_voz("groqModel", tr!("Modelo de Groq"), &DE_GROQ, &v.groq_model, cx),
                t,
            ))
            .child(llave(respaldo, &self.pantalla.focos[RESPALDO], window, t, cambiar))
            .child(subtitulo(tr!("Modelos en esta PC")))
            .children(e.models.iter().map(|m| self.fila_modelo(m, m.id == v.model, e.local, cx)))
            .into_any_element()
    }

    fn fila_modelo(&self, m: &Modelo, en_uso: bool, se_puede: bool, cx: &Context<Self>) -> AnyElement {
        let t = cx.global::<Tema>();
        let peso = pesa(if m.downloaded { m.on_disk } else { m.size });
        let boton = |que: &str, texto: &'static str| chico(SharedString::from(format!("{que}-{}", m.id)), texto, t);
        let (id, borrar) = (m.id.clone(), m.clone());
        let control = if m.downloading {
            let pct = if m.size > 0 {
                (100. * m.on_disk as f32 / m.size as f32).min(99.)
            } else {
                0.
            };
            div()
                .flex()
                .items_center()
                .gap_3()
                .child(barra(pct, t.acento, t).w(med(120.)))
                .child(div().w(med(36.)).child(format!("{pct:.0}%")))
        } else if !m.downloaded {
            let bajar = boton("bajar", tr!("Descargar")).map(|d| {
                if se_puede {
                    d.on_click(cx.listener(move |v, _, _, cx| {
                        let ruta = format!("/api/voz/modelos/{id}");
                        v.hacer(
                            move |s| s.enviar("POST", &ruta, json!({})).map(|_| Value::Null),
                            |v, _, cx| v.leer_voz(cx),
                            cx,
                        )
                    }))
                } else {
                    d.opacity(0.4)
                        .cursor_default()
                        .tooltip(cartel(tr!("En esta PC falta whisper-local")))
                }
            });
            div().child(bajar)
        } else if en_uso {
            div().px_3().text_color(acercar(t.bien, t)).child(tr!("En uso")) // no se ofrece borrarlo: el servidor tampoco lo deja
        } else {
            div()
                .flex()
                .gap_2()
                .child(boton("borrar", tr!("Borrar…")).on_click(cx.listener(move |v, _, window, cx| v.borrar_modelo(&borrar, window, cx))))
                .child(boton("usar", tr!("Usar")).on_click(cx.listener(move |v, _, _, cx| v.poner_voz("model", json!(id), cx))))
        };
        let nota = if peso.is_empty() {
            m.note.clone()
        } else {
            format!("{peso} · {}", m.note)
        };
        let nombre = m.label.clone();
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap_5()
            .py(med(8.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(nombre)
                    .child(div().text_size(med(12.)).text_color(t.apagado).child(nota))
                    .when(!m.error.is_empty(), |d| {
                        d.child(div().text_size(med(12.)).text_color(t.mal).child(m.error.clone()))
                    }),
            )
            .child(div().flex_none().child(control))
            .into_any_element()
    }

    fn cargar_clave_groq(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let armar = |f: &Formulario, cx: &App| -> Result<Trabajo, SharedString> {
            let clave = f.valor("clave", cx);
            if clave.is_empty() {
                return Err(tr!("Pegá la clave.").into());
            }
            Ok(Box::new(move |s| {
                s.enviar("PUT", "/api/voz/groq", json!({"key": clave})).map(|_| Value::Null)
            }))
        };
        let listo: Listo = Rc::new(|v, _, _, cx| {
            v.leer_voz(cx);
            v.contar(tr!("Clave guardada"), cx);
        });
        let f = cx.new(|cx| {
            Formulario::new(tr!("Clave de Groq"), tr!("Guardar"), armar, listo, cx)
                .texto(tr!(
                    "Se crea en console.groq.com, en API Keys. Queda guardada solo en tu PC y no se vuelve a mostrar."
                ))
                .secreto("clave", tr!("Clave"), "gsk_…", cx)
        });
        self.abrir_formulario(f, window, cx);
    }

    fn borrar_clave_groq(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let d = cx.new(|cx| {
            Dialogo::confirmar(
                tr!("¿Borrar la clave de Groq?"),
                tr!("Para volver a usarla vas a tener que cargarla de nuevo."),
                tr!("Borrar"),
                cx,
            )
        });
        let hacer = |v: &mut Self, _: String, _: bool, _: &mut Window, cx: &mut Context<Self>| {
            v.hacer(|s| s.borrar("/api/voz/groq"), |v, _, cx| v.leer_voz(cx), cx)
        };
        self.preguntar(d, Box::new(hacer), window, cx);
    }

    fn borrar_modelo(&mut self, m: &Modelo, window: &mut Window, cx: &mut Context<Self>) {
        let texto = trf!(
            "Libera {}. Se puede volver a descargar.",
            "Frees {}. You can download it again.",
            pesa(m.on_disk)
        );
        let d = cx.new(|cx| Dialogo::confirmar(trf!("¿Borrar {}?", "Delete {}?", m.label), texto, tr!("Borrar"), cx));
        let ruta = format!("/api/voz/modelos/{}", m.id);
        let hacer = move |v: &mut Self, _: String, _: bool, _: &mut Window, cx: &mut Context<Self>| {
            v.hacer(move |s| s.borrar(&ruta), |v, _, cx| v.leer_voz(cx), cx)
        };
        self.preguntar(d, Box::new(hacer), window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dice_que_falta_para_dictar() {
        let voz = |p: &str| Voz {
            provider: p.into(),
            model: "small".into(),
            ..Default::default()
        };
        let mut e = Equipo::default();
        assert!(falta(&voz("groq"), &e).unwrap().contains("clave"));
        assert!(falta(&voz("local"), &e).unwrap().contains("whisper-local"));
        (e.local, e.has_groq_key) = (true, true);
        assert!(falta(&voz("local"), &e).unwrap().contains("descargado"));
        assert!(falta(&voz("groq"), &e).is_none());
        e.models = vec![Modelo {
            id: "small".into(),
            downloaded: true,
            ..Default::default()
        }];
        assert!(falta(&voz("local"), &e).is_none());
    }

    #[test]
    fn el_peso_se_lee() {
        assert_eq!([0, 460_000_000, 3_090_000_000].map(pesa), ["", "460 MB", "3,1 GB"]);
    }
}
