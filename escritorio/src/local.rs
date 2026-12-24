//! La terminal de abajo: un shell de esta máquina, parado en la carpeta de la sesión. No es una sesión del servidor a propósito:
//! sería una fila más en la lista y en el celular por cada `ls`. Habla los mismos mensajes que el servidor, así la pantalla, el
//! teclado y el mouse son los de cualquier terminal. Vive lo que vive la ventana.
#[cfg_attr(windows, path = "local/windows.rs")]
#[cfg_attr(not(windows), path = "local/unix.rs")]
mod propio;

use std::{
    collections::HashMap,
    path::Path,
    sync::{Mutex, MutexGuard, PoisonError},
};

use alacritty_terminal::{
    event::WindowSize,
    tty::{self, Options, Pty},
};
use anyhow::{Result, bail};
use futures::{
    FutureExt, StreamExt,
    channel::mpsc::{UnboundedReceiver, UnboundedSender},
    pin_mut, select,
};
use serde::Deserialize;
use serde_json::json;

use crate::{conexion::Entrada, remoto};
#[cfg(windows)]
pub use propio::limpiar_entorno;

#[derive(Deserialize)]
#[serde(tag = "t")]
enum Orden {
    #[serde(rename = "i")]
    Escribir { d: String },
    #[serde(rename = "r")]
    Tam { cols: u16, rows: u16 },
}

fn medida(cols: u16, rows: u16) -> WindowSize {
    WindowSize {
        num_cols: cols,
        num_lines: rows,
        cell_width: 1,
        cell_height: 1,
    }
}

/// Soltar un Pty espera a que el shell termine: se hace en otro hilo para no congelar la ventana.
struct Hijo(Option<Pty>);
impl Drop for Hijo {
    fn drop(&mut self) {
        let pty = self.0.take();
        std::thread::spawn(move || drop(pty));
    }
}

/// Lo que dejó otra sesión de Claude Code en el entorno, si la ventana se abrió desde una: con eso puesto, un claude lanzado
/// acá no guarda la conversación. Son las mismas que limpia el servidor (internal/profiles, Env).
fn sobra(k: &str) -> bool {
    ["CLAUDE_CODE_", "CLAUDE_AGENT_SDK", "CLAUDE_PREVIEW", "CPM_"]
        .iter()
        .any(|p| k.starts_with(p))
        || ["CLAUDECODE", "CLAUDE_PID", "CLAUDE_CONFIG_DIR"].contains(&k)
}

fn opciones(carpeta: &str) -> Options {
    let env = HashMap::from([("TERM".into(), "xterm-256color".into()), ("COLORTERM".into(), "truecolor".into())]);
    // La carpeta de una sesión de otra PC está allá: la terminal también.
    match remoto::otra() {
        Some(o) => propio::con_programa("ssh", o.terminal(carpeta), env),
        None => propio::opciones(carpeta, env),
    }
}

fn tomar<'a, 'p>(pty: &'a Mutex<&'p mut Pty>) -> MutexGuard<'a, &'p mut Pty> {
    pty.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Termina cuando termina el shell o cuando la ventana suelta la terminal.
pub async fn shell(carpeta: String, tx: UnboundedSender<Entrada>, mut rx: UnboundedReceiver<String>) {
    if let Err(e) = correr(&carpeta, &tx, &mut rx).await {
        let motivo = trf!("No se pudo abrir la terminal: {e:#}\r\n", "Couldn't open the terminal: {e:#}\r\n");
        tx.unbounded_send(Entrada::Datos(motivo.into())).ok();
        while rx.next().await.is_some() {} // queda abierta para que se pueda leer
    }
}

async fn correr(carpeta: &str, tx: &UnboundedSender<Entrada>, rx: &mut UnboundedReceiver<String>) -> Result<()> {
    // El mismo saludo que manda el servidor: tamaño y repetición de lo guardado, que acá está vacía.
    tx.unbounded_send(Entrada::Abierta)?;
    tx.unbounded_send(Entrada::Texto(json!({"t": "size", "cols": 80, "rows": 24}).to_string()))?;
    tx.unbounded_send(Entrada::Datos(vec![]))?;
    if remoto::otra().is_none() && !Path::new(carpeta).is_dir() {
        bail!(trf!("la carpeta {carpeta} ya no existe", "the folder {carpeta} no longer exists"));
    }
    // El shell arranca recién cuando se sabe cuánto entra: si no, dibuja el prompt para otro ancho.
    let (cols, rows) = loop {
        match rx.next().await.map(|m| serde_json::from_str(&m)) {
            None => return Ok(()),
            Some(Ok(Orden::Tam { cols, rows })) => break (cols, rows),
            _ => {}
        }
    };
    let mut hijo = Hijo(Some(tty::new(&opciones(carpeta), medida(cols, rows), 0)?));
    let Some(pty) = hijo.0.as_mut() else { return Ok(()) };
    let canal = propio::Canal::new(pty)?;
    let teclas = async {
        while let Some(m) = rx.next().await {
            match serde_json::from_str(&m) {
                Ok(Orden::Escribir { d }) => canal.escribir(d.as_bytes()).await?,
                Ok(Orden::Tam { cols, rows }) => canal.medir(medida(cols, rows)),
                Err(_) => {}
            }
        }
        anyhow::Ok(())
    }
    .fuse();
    let pantalla = async {
        let mut b = vec![0; 64 * 1024];
        while let n @ 1.. = canal.leer(&mut b).await {
            if tx.unbounded_send(Entrada::Datos(b[..n].to_vec())).is_err() {
                break;
            }
        }
        anyhow::Ok(())
    }
    .fuse();
    pin_mut!(teclas, pantalla);
    select! { r = teclas => r, r = pantalla => r }
}

#[cfg(test)]
mod tests {
    use futures::channel::mpsc::unbounded;

    use super::*;

    fn mandar(tx: &UnboundedSender<String>, d: &str) {
        tx.unbounded_send(json!({"t": "i", "d": d}).to_string()).unwrap();
    }

    /// Una carpeta que está en cualquier máquina, y cómo la nombra el shell (en Windows, Git Bash).
    const CARPETA: (&str, &str) = if cfg!(windows) {
        (r"C:\Windows", "/c/Windows")
    } else {
        ("/usr/share", "/usr/share")
    };

    #[test]
    fn el_shell_arranca_en_la_carpeta_con_su_tamano_y_termina_con_exit() {
        let (tx, mut sale) = unbounded();
        let (entra, rx) = unbounded();
        entra.unbounded_send(json!({"t": "r", "cols": 91, "rows": 33}).to_string()).unwrap();
        mandar(&entra, "echo \"[$PWD $(stty size)]\"; sleep 60\r");
        let tarea = smol::spawn(shell(CARPETA.0.into(), tx, rx));
        let mut todo = String::new();
        smol::block_on(async {
            while let Some(e) = sale.next().await {
                if let Entrada::Datos(d) = e {
                    todo += &String::from_utf8_lossy(&d);
                }
                if todo.contains(&format!("[{} 33 91]", CARPETA.1)) {
                    // El Ctrl+C tiene que llegar al programa: si no, `exit` recién se leería después del sleep.
                    smol::Timer::after(std::time::Duration::from_millis(300)).await;
                    mandar(&entra, "\x03");
                    // Aparte: al cortar, la consola de Windows descarta lo que venga pegado al Ctrl+C.
                    smol::Timer::after(std::time::Duration::from_millis(500)).await;
                    mandar(&entra, "exit\r");
                    break;
                }
            }
            let tope = async {
                smol::Timer::after(std::time::Duration::from_secs(10)).await;
                panic!("no terminó: {todo}")
            };
            smol::future::or(tarea, tope).await;
        });
    }

    #[test]
    fn una_carpeta_que_no_existe_se_explica() {
        let (tx, mut sale) = unbounded();
        let (entra, rx) = unbounded();
        drop(entra);
        smol::block_on(shell("/no/existe".into(), tx, rx));
        let mut todo = String::new();
        while let Ok(e) = sale.try_recv() {
            if let Entrada::Datos(d) = e {
                todo += &String::from_utf8_lossy(&d);
            }
        }
        assert!(todo.contains("/no/existe ya no existe"));
    }
}
