//! Lo que cambia según el sistema: dónde está cada carpeta y cómo se corre un programa.
use std::{ffi::OsStr, path::PathBuf, process::Command};

pub fn casa() -> Option<PathBuf> {
    std::env::home_dir().filter(|p| !p.as_os_str().is_empty())
}

fn puesta(variable: &str) -> Option<PathBuf> {
    std::env::var_os(variable).map(PathBuf::from).filter(|p| p.is_absolute())
}

/// La misma carpeta que usa el servidor (os.UserConfigDir de Go): de ahí se lee la lista de otras PCs.
pub fn configuracion() -> Option<PathBuf> {
    let base = if cfg!(windows) {
        puesta("APPDATA")
    } else if cfg!(target_os = "macos") {
        casa().map(|c| c.join("Library/Application Support"))
    } else {
        puesta("XDG_CONFIG_HOME").or_else(|| Some(casa()?.join(".config")))
    };
    Some(base?.join("claude-manager"))
}

/// Lo que guarda esta ventana.
pub fn estado() -> Option<PathBuf> {
    let base = if cfg!(windows) {
        puesta("LOCALAPPDATA")
    } else {
        puesta("XDG_STATE_HOME").or_else(|| Some(casa()?.join(".local/state")))
    };
    Some(base?.join("claude-manager"))
}

/// Un programa de consola corrido desde acá. En Windows, sin esto, cada uno abriría una ventana negra.
pub fn orden(programa: impl AsRef<OsStr>) -> Command {
    #[allow(unused_mut, reason = "solo cambia en Windows")]
    let mut c = Command::new(programa);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000); // CREATE_NO_WINDOW
    c
}

/// `C:\Users\x` con las barras de todos lados. El servidor acepta las dos, y así el resto de la ventana conoce una sola.
/// En los otros sistemas `\` es una letra más de un nombre: solo se toca lo que empieza como una ruta de Windows.
pub fn con_barras(ruta: &str) -> String {
    if es_de_windows(ruta) {
        ruta.replace('\\', "/")
    } else {
        ruta.to_string()
    }
}

fn es_de_windows(ruta: &str) -> bool {
    let b = ruta.as_bytes();
    ruta.starts_with(r"\\") || (b.len() > 2 && b[0].is_ascii_alphabetic() && b[1] == b':' && b"\\/".contains(&b[2]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solo_cambia_las_rutas_de_windows() {
        assert_eq!(con_barras(r"C:\Users\x\mi repo"), "C:/Users/x/mi repo");
        assert_eq!(con_barras(r"\\equipo\datos"), "//equipo/datos");
        assert_eq!(con_barras(r"/home/x/raro\nombre"), r"/home/x/raro\nombre");
    }
}
