//! Dictar en una sesión. El texto queda escrito sin mandarse: ahí mismo se corrige, y una mala transcripción no le llega sola a claude.
use gpui::WeakEntity;

use super::*;
use crate::{
    medida::med,
    microfono::{Microfono, Oido},
    piezas::{accion, chico},
    voz::{BARRAS, Voz, onda},
};

/// Lo que recibe el texto. Se fija al empezar: mientras se habla se puede mirar otra sesión.
enum Destino {
    Terminal(WeakEntity<Terminal>),
    Chat(WeakEntity<Chat>),
}

pub(super) struct Dictado {
    mic: Option<Microfono>, // sin él, se está transcribiendo
    destino: Destino,
    nombre: String,
    mandar: bool,     // en el chat: al terminar sale solo
    _tarea: Task<()>, // soltarla descarta lo que falte
}

#[derive(Deserialize)]
struct Transcripto {
    text: String,
}

impl Dictado {
    /// None: ya no se graba. Lo callado del principio se va tirando.
    pub(super) fn oido(&self) -> Option<Oido> {
        self.mic.as_ref().map(Microfono::oido)
    }

    pub(super) fn voz(&self) -> Voz {
        match &self.mic {
            Some(m) => Voz::Grabando {
                niveles: m.niveles(BARRAS),
                segundos: m.segundos(),
                mudo: m.mudo(),
            },
            None => Voz::Transcribiendo,
        }
    }
}

impl Ventana {
    pub(super) fn dictando(&self) -> bool {
        self.dictado.is_some()
    }

    pub(super) fn alternar_dictado(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.conversando() {
            return self.cortar_conversa(cx);
        }
        match &self.dictado {
            None => self.dictar(window, cx),
            Some(d) if d.mic.is_some() => self.terminar_dictado(cx),
            Some(_) => {}
        }
    }

    /// Lo que se pide desde la caja del chat.
    pub(super) fn dictar_en_chat(&mut self, d: chat::Dictar, window: &mut Window, cx: &mut Context<Self>) {
        // El botón es de esa caja: aunque se venga de escribir en la terminal de abajo, lo dictado va ahí.
        if let Some(f) = self.foco_principal(cx) {
            window.focus(&f, cx);
        }
        match d {
            chat::Dictar::Alternar => self.alternar_dictado(window, cx),
            chat::Dictar::Descartar => self.cancelar_dictado(cx),
            chat::Dictar::Conversar => self.conversar(cx),
            chat::Dictar::Mandar if self.conversando() => self.apurar_conversa(cx),
            chat::Dictar::Mandar => {
                if let Some(d) = &mut self.dictado {
                    d.mandar = true; // también si ya se está transcribiendo
                }
                self.terminar_dictado(cx);
            }
        }
    }

    /// Le pasa a la caja del chat lo que tiene que mostrar.
    fn reflejar_dictado(&self, cx: &mut Context<Self>) {
        if self.conversando() {
            return self.reflejar_conversa(cx);
        }
        if let Some(d) = &self.dictado
            && let Destino::Chat(c) = &d.destino
        {
            c.update(cx, |c, cx| c.poner_voz(Some(d.voz()), cx)).ok();
        }
    }

    pub(super) fn soltar_dictado(&mut self, cx: &mut Context<Self>) -> Option<Dictado> {
        let d = self.dictado.take()?;
        if let Destino::Chat(c) = &d.destino
            && !self.conversando()
        {
            c.update(cx, |c, cx| c.poner_voz(None, cx)).ok();
        }
        cx.notify();
        Some(d)
    }

    fn dictar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(s) = self.sesion().cloned().filter(|_| self.en_sesion()) else {
            return self.avisar(tr!("Elegí una sesión para dictarle.").into(), cx);
        };
        let abajo = self.abajo.get(&s.id).filter(|a| a.focus_handle(cx).is_focused(window));
        let destino = match (abajo, self.chat(), self.actual()) {
            (Some(t), ..) | (None, None, Some(t)) => Destino::Terminal(t.downgrade()),
            (None, Some(c), _) => Destino::Chat(c.downgrade()),
            _ => return,
        };
        self.grabar(destino, s.titulo(), cx);
    }

    /// Para el modo conversación. Devuelve si empezó a grabar.
    pub(super) fn dictar_al_chat(&mut self, c: WeakEntity<Chat>, cx: &mut Context<Self>) -> bool {
        let nombre = self.sesion().map(Sesion::titulo).unwrap_or_default();
        self.grabar(Destino::Chat(c), nombre, cx)
    }

    fn grabar(&mut self, destino: Destino, nombre: String, cx: &mut Context<Self>) -> bool {
        let mic = match Microfono::abrir() {
            Ok(m) => m,
            Err(e) => {
                self.avisar(format!("{e:#}"), cx);
                return false;
            }
        };
        // El modelo de esta PC tarda en cargar: que lo haga mientras se habla. Si falla, se sabrá al transcribir.
        let serv = self.serv.clone();
        cx.background_executor()
            .spawn(async move { serv.enviar("POST", "/api/transcribe/warm", json!({})).ok() })
            .detach();
        let tarea = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(100)).await;
                let sigue = this.update(cx, |v, cx| {
                    let fin = v.dictado.as_ref().and_then(|d| d.mic.as_ref()).map(Microfono::terminado);
                    v.reflejar_dictado(cx);
                    cx.notify();
                    if fin == Some(true) {
                        // Esta tarea se reemplaza al terminar: que pase después de salir de ella.
                        let v = cx.weak_entity();
                        cx.defer(move |cx| {
                            v.update(cx, |v, cx| v.terminar_dictado(cx)).ok();
                        });
                    }
                    fin == Some(false)
                });
                if !sigue.unwrap_or(false) {
                    return;
                }
            }
        });
        self.dictado = Some(Dictado {
            mic: Some(mic),
            destino,
            nombre,
            mandar: false,
            _tarea: tarea,
        });
        self.reflejar_dictado(cx);
        cx.notify();
        true
    }

    pub(super) fn terminar_dictado(&mut self, cx: &mut Context<Self>) {
        let Some(d) = &mut self.dictado else { return };
        let Some(mic) = d.mic.take() else { return };
        let serv = self.serv.clone();
        let t = cx.background_executor().spawn(async move {
            let audio = mic.cerrar()?;
            let r: Transcripto = serv.subir("/api/transcribe", "audio/wav", &audio)?;
            anyhow::Ok(r.text.trim().to_string())
        });
        d._tarea = cx.spawn(async move |this, cx| {
            let r = t.await;
            this.update(cx, |v, cx| {
                let Some(d) = v.soltar_dictado(cx) else { return };
                if v.conversando() {
                    return v.conversa_oyo(r, cx);
                }
                match r {
                    Ok(x) if x.is_empty() => v.avisar(tr!("No se entendió nada de lo dictado.").into(), cx),
                    Ok(x) => v.escribir_dictado(d, x, cx),
                    Err(e) => v.avisar(format!("{e:#}"), cx),
                }
            })
            .ok();
        });
        self.reflejar_dictado(cx);
        cx.notify();
    }

    fn escribir_dictado(&mut self, d: Dictado, texto: String, cx: &mut Context<Self>) {
        let con_aire = format!("{texto} "); // lo próximo que se dicte o se escriba no queda pegado
        let r = match &d.destino {
            Destino::Terminal(t) => t.update(cx, |t, cx| t.pegar_texto(&con_aire, cx)),
            Destino::Chat(c) => c.update(cx, |c, cx| {
                c.escribir(&con_aire, cx);
                if d.mandar {
                    c.enviar(cx);
                }
            }),
        };
        if r.is_err() {
            crate::portapapeles::copiar(texto, cx);
            self.avisar(
                trf!(
                    "«{}» ya no está abierta: lo dictado quedó copiado.",
                    "“{}” is no longer open: your dictation was copied.",
                    d.nombre
                ),
                cx,
            );
        }
    }

    pub(super) fn cancelar_dictado(&mut self, cx: &mut Context<Self>) {
        self.cortar_conversa(cx);
        self.soltar_dictado(cx);
    }

    /// Si es el chat que está a la vista.
    pub(super) fn se_mira(&self, c: &WeakEntity<Chat>) -> bool {
        self.en_sesion() && self.chat().is_some_and(|x| x.entity_id() == c.entity_id())
    }

    /// Para la terminal, arriba: abajo está lo que se escribe. El chat lo muestra en su caja, y acá solo si se pasó a mirar otra cosa.
    /// Centrada sobre la conversación. `derecha` es lo que ocupa el panel de ese lado.
    pub(super) fn dibujar_dictado(&self, derecha: f32, cx: &mut Context<Self>) -> Option<Div> {
        let d = self.dictado.as_ref()?;
        if let Destino::Chat(c) = &d.destino
            && self.se_mira(c)
        {
            return None;
        }
        let t = cx.global::<Tema>();
        let adentro = match d.voz() {
            Voz::Grabando { niveles, segundos, mudo } => {
                let texto = if segundos >= 3 && mudo {
                    div().text_color(t.aviso).child(tr!("No se oye nada"))
                } else {
                    div().text_color(t.apagado).child(d.nombre.clone())
                };
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .gap_3()
                    .child(icono("microfono", t.mal).size(med(16.)))
                    .child(onda(&niveles, segundos, t))
                    .child(texto.flex_1().min_w_0().truncate())
                    .child(
                        chico("d-listo", tr!("Listo"), t)
                            .tooltip(cartel(tr!("Escribirlo en la sesión, sin mandarlo (Ctrl+Shift+M)")))
                            .on_click(cx.listener(|v, _, _, cx| v.terminar_dictado(cx))),
                    )
            }
            _ => div()
                .flex()
                .flex_1()
                .min_w_0()
                .items_center()
                .gap_3()
                .child(icono("microfono", t.apagado).size(med(16.)))
                .child(div().flex_none().child(tr!("Transcribiendo…")))
                .child(div().flex_1().min_w_0().truncate().text_color(t.apagado).child(d.nombre.clone())),
        };
        let caja = div()
            .occlude()
            .flex()
            .items_center()
            .gap_2()
            .w(med(520.))
            .max_w_full()
            .h(med(46.))
            .pl_4()
            .pr_2()
            .rounded_lg()
            .bg(t.flota)
            .border_1()
            .border_color(t.linea_flota)
            .shadow_lg()
            .child(adentro)
            .child(
                accion("d-no", "cerrar", t.apagado, t)
                    .tooltip(cartel(tr!("Descartar (Esc)")))
                    .on_click(cx.listener(|v, _, _, cx| v.cancelar_dictado(cx))),
            );
        let lista = if self.acomodo.oculto || self.solo { 0. } else { self.acomodo.ancho };
        let arriba = if self.solo { 52. } else { 92. }; // sin pestañas, la cabecera sube
        Some(
            div()
                .absolute()
                .top(med(arriba))
                .left(med(lista))
                .right(med(derecha))
                .px_3()
                .flex()
                .justify_center()
                .child(caja),
        )
    }
}
