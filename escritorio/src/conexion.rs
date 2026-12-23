//! Un WebSocket que se reconecta solo. Corre en el ejecutor de fondo: la interfaz nunca espera a la red.
use std::time::Duration;

use anyhow::Result;
use async_tungstenite::{client_async, tungstenite::Message};
use futures::{
    FutureExt, StreamExt,
    channel::mpsc::{UnboundedReceiver, UnboundedSender},
    pin_mut, select,
};

use crate::api::Servidor;

pub enum Entrada {
    /// Conexión nueva: el servidor va a mandar el tamaño y a repetir lo guardado.
    Abierta,
    Texto(String),
    Datos(Vec<u8>),
}

/// Mantiene la conexión hasta que la interfaz suelta su lado del canal.
pub async fn enlace(serv: Servidor, ruta: String, tx: UnboundedSender<Entrada>, mut rx: UnboundedReceiver<String>) {
    while !tx.is_closed() {
        // Lo que se tecleó sin conexión se descarta: mandarlo de golpe al volver escribiría en claude algo ya viejo.
        while rx.try_recv().is_ok() {}
        if let Ok(false) = una_vez(&serv, &ruta, &tx, &mut rx).await {
            return;
        }
        smol::Timer::after(Duration::from_millis(800)).await;
    }
}

/// Devuelve false cuando la interfaz ya no está.
async fn una_vez(serv: &Servidor, ruta: &str, tx: &UnboundedSender<Entrada>, rx: &mut UnboundedReceiver<String>) -> Result<bool> {
    let tcp = smol::net::TcpStream::connect(("127.0.0.1", serv.entrada)).await?;
    tcp.set_nodelay(true)?; // sin esto Nagle junta teclas y se siente en el eco
    let (ws, _) = client_async(serv.pedido_ws(ruta)?, tcp).await?;
    let (mut salida, mut entrada) = ws.split();
    if tx.unbounded_send(Entrada::Abierta).is_err() {
        return Ok(false);
    }
    let escribir = async {
        while let Some(m) = rx.next().await {
            salida.send(Message::text(m)).await?;
        }
        anyhow::Ok(false)
    }
    .fuse();
    let leer = async {
        while let Some(m) = entrada.next().await {
            let e = match m? {
                Message::Text(t) => Entrada::Texto(t.to_string()),
                Message::Binary(b) => Entrada::Datos(b.into()),
                Message::Close(_) => return Ok(true),
                _ => continue,
            };
            if tx.unbounded_send(e).is_err() {
                return Ok(false);
            }
        }
        anyhow::Ok(true)
    }
    .fuse();
    pin_mut!(escribir, leer);
    select! { r = escribir => r, r = leer => r }
}
