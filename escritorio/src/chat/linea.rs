//! Lo que el chat habla con el servidor: el historial por HTTP y, si claude corre, lo que va pasando por WebSocket.
use anyhow::Result;
use async_tungstenite::{
    client_async,
    tungstenite::{self, Message},
};
use futures::{StreamExt, channel::mpsc::UnboundedSender};
use serde::Deserialize;

use super::reductor::{Estado, Evento};
use crate::api::Servidor;

/// Por qué se cortó. Los tres primeros los avisa el servidor.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cierre {
    Recargar, // lo pedido ya salió de su memoria: hay que traer todo de nuevo
    Atrasada, // esta ventana no dio abasto: se sigue desde el último evento
    Fin,      // claude terminó; vuelve a arrancar con el próximo mensaje
    Caida,
}

pub enum Paso {
    Abierta,
    Evento(Evento),
}

#[derive(Deserialize)]
struct Historial {
    eventos: Vec<Evento>,
    viva: bool,
    #[serde(default)]
    trabajando: bool,
}

/// Bloquea. Trae la conversación sin arrancar claude; dice además si claude está corriendo.
pub fn historial(s: &Servidor, sesion: &str) -> Result<(Estado, bool)> {
    let h: Historial = s.leer(&format!("/api/sessions/{sesion}/convo"))?;
    let mut e = Estado::default();
    h.eventos.iter().for_each(|x| e.aplicar(x));
    // El historial no guarda dónde terminó cada turno: si hay uno abierto lo sabe el servidor.
    if h.trabajando {
        e.resultado = None;
    } else {
        e.resultado.get_or_insert_default();
    }
    Ok((e, h.viva))
}

/// Sigue la conversación hasta que se corta, y dice por qué. `tx` cerrado = el chat ya no está.
pub async fn seguir(s: Servidor, sesion: String, desde: u64, tx: UnboundedSender<Paso>) -> Cierre {
    match leer(&s, &sesion, desde, tx).await {
        Ok(c) => c,
        // Entre pedir el historial y conectarse, claude pudo haber terminado.
        Err(e) => match e.downcast_ref() {
            Some(tungstenite::Error::Http(r)) if r.status() == 409 => Cierre::Fin,
            _ => Cierre::Caida,
        },
    }
}

async fn leer(s: &Servidor, sesion: &str, desde: u64, tx: UnboundedSender<Paso>) -> Result<Cierre> {
    let tcp = smol::net::TcpStream::connect(("127.0.0.1", s.entrada)).await?;
    let (mut ws, _) = client_async(s.pedido_ws(&format!("/ws/convo/{sesion}?desde={desde}"))?, tcp).await?;
    tx.unbounded_send(Paso::Abierta)?;
    while let Some(m) = ws.next().await {
        match m? {
            Message::Text(t) => {
                // Un evento ilegible se saltea: no vale perder la conversación por uno.
                if let Ok(e) = serde_json::from_str(&t) {
                    tx.unbounded_send(Paso::Evento(e))?;
                }
            }
            Message::Close(c) => return Ok(por_codigo(c.map(|c| c.code.into()))),
            _ => {}
        }
    }
    Ok(Cierre::Caida)
}

fn por_codigo(c: Option<u16>) -> Cierre {
    match c {
        Some(4000) => Cierre::Recargar,
        Some(4001) => Cierre::Atrasada,
        Some(4002) => Cierre::Fin,
        _ => Cierre::Caida,
    }
}
