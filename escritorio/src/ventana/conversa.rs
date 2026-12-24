//! El modo conversación: se habla, una pausa cierra el mensaje, y cuando claude termina se vuelve a escuchar.
//! Lo transcripto se muestra unos segundos antes de salir: un ruido o una charla al lado no le tienen que llegar solos a claude.
//! Los permisos no se contestan por voz: una palabra mal entendida podría aprobar algo que no se quería.
use gpui::WeakEntity;

use super::*;
use crate::{
    microfono::Oido,
    voz::{Turno, Voz},
};

const PASO: Duration = Duration::from_millis(100);
const ANTES_DE_MANDAR: u32 = 25; // pasos
const SIN_HABLAR: u32 = 2 * 60 * 10; // el micrófono no queda abierto si uno se fue
const SIN_ARRANCAR: u32 = 60 * 10;

#[derive(Debug, PartialEq)]
enum Etapa {
    /// Grabando o transcribiendo: cuál de las dos lo sabe el dictado.
    Oyendo {
        callado: u32,
    },
    PorMandar {
        faltan: u32,
        texto: String,
    },
    /// Con el micrófono apagado.
    Esperando(Espera),
}

/// Entre que se manda y que claude arranca, el turno anterior figura terminado: hay que verlo empezar para creerle al final.
#[derive(Debug, Default, PartialEq)]
struct Espera {
    empezo: bool,
    pasos: u32,
}

#[derive(Debug, PartialEq)]
enum Sigue {
    Esperar,
    Escuchar,
    NoArranco,
}

impl Espera {
    fn paso(&mut self, trabaja: bool) -> Sigue {
        if trabaja {
            self.empezo = true;
            return Sigue::Esperar;
        }
        self.pasos += 1;
        match self {
            Self { empezo: true, .. } => Sigue::Escuchar,
            Self { pasos: SIN_ARRANCAR.., .. } => Sigue::NoArranco,
            _ => Sigue::Esperar,
        }
    }
}

pub(super) struct Conversa {
    chat: WeakEntity<Chat>,
    etapa: Etapa,
    vuelta: usize, // de cuál es el reloj: uno viejo no mueve a la conversación nueva
}

impl Ventana {
    pub(super) fn conversando(&self) -> bool {
        self.conversa.is_some()
    }

    pub(super) fn conversar(&mut self, cx: &mut Context<Self>) {
        if self.conversando() || self.dictando() || !self.en_sesion() {
            return;
        }
        let Some(chat) = self.chat().map(Entity::downgrade) else { return };
        self.vueltas += 1;
        let vuelta = self.vueltas;
        self.conversa = Some(Conversa {
            chat,
            etapa: Etapa::Oyendo { callado: 0 },
            vuelta,
        });
        self.escuchar(cx);
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(PASO).await;
                let sigue = this.update(cx, |v, cx| {
                    if v.conversa.as_ref().is_none_or(|c| c.vuelta != vuelta) {
                        return false;
                    }
                    v.paso_conversa(cx);
                    true
                });
                if !sigue.unwrap_or(false) {
                    return;
                }
            }
        })
        .detach();
    }

    /// Apaga el micrófono. Lo que ya quedó escrito en la caja se conserva.
    pub(super) fn cortar_conversa(&mut self, cx: &mut Context<Self>) {
        let Some(c) = self.conversa.take() else { return };
        self.soltar_dictado(cx);
        c.chat.update(cx, |c, cx| c.poner_voz(None, cx)).ok();
        cx.notify();
    }

    fn cortar_porque(&mut self, motivo: &str, cx: &mut Context<Self>) {
        self.cortar_conversa(cx);
        self.avisar(
            trf!("Se apagó el modo conversación: {motivo}", "Conversation mode turned off: {motivo}"),
            cx,
        );
    }

    fn escuchar(&mut self, cx: &mut Context<Self>) {
        let Some(c) = &mut self.conversa else { return };
        c.etapa = Etapa::Oyendo { callado: 0 };
        let chat = c.chat.clone();
        if !self.dictar_al_chat(chat, cx) {
            self.cortar_conversa(cx); // el motivo ya se avisó
        }
    }

    fn paso_conversa(&mut self, cx: &mut Context<Self>) {
        let Some(c) = &self.conversa else { return };
        let Some(chat) = c.chat.upgrade().filter(|_| self.se_mira(&c.chat)) else {
            return self.cortar_porque(tr!("dejaste de mirar ese chat."), cx);
        };
        let oido = self.dictado.as_ref().and_then(dictado::Dictado::oido);
        let Some(c) = &mut self.conversa else { return };
        match &mut c.etapa {
            Etapa::Oyendo { callado } => match oido {
                Some(Oido::Pausa) => self.terminar_dictado(cx),
                Some(Oido::Nada) => {
                    *callado += 1;
                    if *callado >= SIN_HABLAR {
                        self.cortar_porque(tr!("pasaron dos minutos sin que hablaras."), cx);
                    }
                }
                Some(Oido::Hablando) => *callado = 0,
                None => {} // se está transcribiendo
            },
            Etapa::PorMandar { faltan, texto } => {
                if chat.read(cx).texto(cx) != *texto {
                    return self.cortar_conversa(cx); // se puso a corregirlo: lo manda a mano
                }
                *faltan = faltan.saturating_sub(1);
                if *faltan == 0 {
                    self.mandar_conversa(cx);
                }
            }
            Etapa::Esperando(e) => {
                let ch = chat.read(cx);
                if ch.fallado() {
                    return self.cortar_conversa(cx); // el motivo está arriba de la caja
                }
                match e.paso(ch.trabajando()) {
                    Sigue::Esperar => {}
                    Sigue::Escuchar => self.escuchar(cx),
                    Sigue::NoArranco => self.cortar_porque(tr!("Claude no arrancó."), cx),
                }
            }
        }
        self.reflejar_conversa(cx);
    }

    fn mandar_conversa(&mut self, cx: &mut Context<Self>) {
        let Some(c) = &mut self.conversa else { return };
        c.etapa = Etapa::Esperando(Espera::default());
        c.chat.update(cx, |c, cx| c.enviar(cx)).ok();
    }

    /// Sin esperar la pausa ni la cuenta.
    pub(super) fn apurar_conversa(&mut self, cx: &mut Context<Self>) {
        match self.conversa.as_ref().map(|c| &c.etapa) {
            Some(Etapa::Oyendo { .. }) => self.terminar_dictado(cx),
            Some(Etapa::PorMandar { .. }) => self.mandar_conversa(cx),
            _ => {}
        }
        self.reflejar_conversa(cx);
    }

    /// Llegó la transcripción de lo que se dijo.
    pub(super) fn conversa_oyo(&mut self, r: anyhow::Result<String>, cx: &mut Context<Self>) {
        match r {
            Ok(x) if x.is_empty() => self.escuchar(cx), // fue un ruido
            Ok(x) => {
                let Some(c) = &mut self.conversa else { return };
                let texto = c.chat.update(cx, |c, cx| {
                    c.escribir(&x, cx);
                    c.texto(cx)
                });
                let Ok(texto) = texto else { return };
                c.etapa = Etapa::PorMandar {
                    faltan: ANTES_DE_MANDAR,
                    texto,
                };
            }
            Err(e) => self.cortar_porque(&format!("{e:#}"), cx),
        }
        self.reflejar_conversa(cx);
    }

    pub(super) fn reflejar_conversa(&self, cx: &mut Context<Self>) {
        let Some(c) = &self.conversa else { return };
        let turno = match &c.etapa {
            Etapa::Oyendo { .. } => match self.dictado.as_ref().map(dictado::Dictado::voz) {
                Some(Voz::Grabando { niveles, .. }) => Turno::Oyendo(niveles),
                _ => Turno::Transcribiendo,
            },
            Etapa::PorMandar { faltan, .. } => Turno::PorMandar(faltan.div_ceil(10)),
            Etapa::Esperando(_) => Turno::Esperando,
        };
        c.chat.update(cx, |c, cx| c.poner_voz(Some(Voz::Conversando(turno)), cx)).ok();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_escucha_hasta_ver_empezar_y_terminar_el_turno() {
        let mut e = Espera::default();
        assert_eq!(e.paso(false), Sigue::Esperar);
        assert_eq!(e.paso(true), Sigue::Esperar);
        assert_eq!(e.paso(false), Sigue::Escuchar);
    }

    #[test]
    fn si_claude_no_arranca_no_espera_para_siempre() {
        let mut e = Espera::default();
        let v: Vec<_> = (0..SIN_ARRANCAR).map(|_| e.paso(false)).collect();
        assert_eq!(v.iter().position(|s| *s == Sigue::NoArranco), Some(SIN_ARRANCAR as usize - 1));
    }
}
