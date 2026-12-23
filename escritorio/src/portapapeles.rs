//! Copiar texto, siempre por acá.
//! En Wayland lo copiado vive en el programa que lo copió: al cerrar esta ventana se perdía, y el sistema quedaba sin nada para pegar.
//! `wl-copy` queda aparte sosteniéndolo, y además no exige que la ventana tenga el foco (claude puede copiar cuando ya se pasó a otra).
//! En macOS y Windows lo guarda el sistema, y en Linux sin `wl-copy` se copia como siempre.
use std::{
    io::Write,
    process::{Command, Stdio},
    sync::{
        OnceLock,
        mpsc::{Sender, channel},
    },
};

use gpui::{App, ClipboardItem};

/// Un solo hilo, para que dos copias seguidas queden en orden: la última es la que vale.
fn cola() -> Option<&'static Sender<String>> {
    static COLA: OnceLock<Option<Sender<String>>> = OnceLock::new();
    COLA.get_or_init(|| {
        let en_wayland = cfg!(target_os = "linux") && std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty());
        let esta = || std::env::split_paths(&std::env::var_os("PATH")?).find(|d| d.join("wl-copy").is_file());
        if !en_wayland || esta().is_none() {
            return None;
        }
        let (tx, rx) = channel::<String>();
        std::thread::spawn(move || {
            for t in rx {
                if let Err(e) = entregar(&t) {
                    eprintln!("wl-copy: {e}");
                }
            }
        });
        Some(tx)
    })
    .as_ref()
}

/// Vuelve cuando el texto ya está puesto: `wl-copy` se va a segundo plano recién ahí.
fn entregar(t: &str) -> std::io::Result<()> {
    let mut p = Command::new("wl-copy")
        .args(["--type", "text/plain"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    if let Some(mut e) = p.stdin.take() {
        e.write_all(t.as_bytes())?;
    }
    match p.wait()? {
        s if s.success() => Ok(()),
        s => Err(std::io::Error::other(s.to_string())),
    }
}

/// Lo que se copió en otra PC. false si acá no hay con qué ponerlo.
pub fn poner(texto: String) -> bool {
    cola().is_some_and(|c| c.send(texto).is_ok())
}

/// La selección del mouse de Linux: se pega con el botón del medio, aparte de lo copiado. Los otros sistemas no la tienen.
pub fn seleccionado(cx: &App) -> Option<String> {
    #[cfg(target_os = "linux")]
    return cx.read_from_primary()?.text();
    #[cfg(not(target_os = "linux"))]
    {
        let _ = cx;
        None
    }
}

pub fn seleccionar(texto: String, cx: &App) {
    #[cfg(target_os = "linux")]
    cx.write_to_primary(ClipboardItem::new_string(texto));
    #[cfg(not(target_os = "linux"))]
    let _ = (texto, cx);
}

pub fn copiar(texto: impl Into<String>, cx: &mut App) {
    let texto = texto.into();
    if texto.is_empty() {
        return;
    }
    match cola() {
        Some(c) => {
            c.send(texto).ok();
        }
        None => cx.write_to_clipboard(ClipboardItem::new_string(texto)),
    }
}
