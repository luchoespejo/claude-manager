//! El shell en Windows, por ConPTY. No es un archivo que avise cuando hay algo: se mira cada tanto, y solo mientras la terminal está
//! abierta.
use std::{collections::HashMap, io, path::PathBuf, sync::Mutex, time::Duration};

use alacritty_terminal::{
    event::{OnResize, WindowSize},
    tty::{EventedPty, EventedReadWrite, Options, Pty, Shell},
};
use anyhow::Result;

const PAUSA: Duration = Duration::from_millis(10);

pub struct Canal<'a>(Mutex<&'a mut Pty>);

impl<'a> Canal<'a> {
    pub fn new(pty: &'a mut Pty) -> Result<Self> {
        Ok(Self(Mutex::new(pty)))
    }

    /// Cero es el final: el shell terminó y no queda nada por mostrar.
    pub async fn leer(&self, b: &mut [u8]) -> usize {
        let mut termino = false;
        loop {
            let n = {
                let mut p = super::tomar(&self.0);
                // Se pregunta antes de leer: lo último que escribió puede llegar junto con el aviso de que terminó.
                let ya = termino;
                termino |= p.next_child_event().is_some();
                let n = io::Read::read(p.reader(), b).unwrap_or(0);
                if n == 0 && ya {
                    return 0;
                }
                n
            };
            if n > 0 {
                return n;
            }
            smol::Timer::after(PAUSA).await;
        }
    }

    pub async fn escribir(&self, mut d: &[u8]) -> Result<()> {
        while !d.is_empty() {
            let n = io::Write::write(super::tomar(&self.0).writer(), d)?;
            d = &d[n..];
            if n == 0 {
                smol::Timer::after(PAUSA).await; // el shell no está leyendo: pegar algo largo no tiene que perderse
            }
        }
        Ok(())
    }

    pub fn medir(&self, m: WindowSize) {
        super::tomar(&self.0).on_resize(m);
    }
}

/// Git Bash si está, que es el que usan las sesiones; si no, PowerShell. El bash de System32 es el de WSL, por eso no se busca en el PATH.
pub fn opciones(carpeta: &str, env: HashMap<String, String>) -> Options {
    let elegido = std::env::var_os("CLAUDE_CODE_GIT_BASH_PATH").map(PathBuf::from);
    let instalados = ["ProgramFiles", "ProgramFiles(x86)"]
        .iter()
        .filter_map(|v| std::env::var_os(v).map(PathBuf::from))
        .chain(std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("Programs")))
        .map(|d| d.join(r"Git\bin\bash.exe"));
    let bash = elegido.into_iter().chain(instalados).find(|p| p.is_file());
    let (programa, args) = match bash {
        Some(b) => (b.to_string_lossy().into_owned(), vec!["--login".into(), "-i".into()]),
        None => ("powershell.exe".into(), vec!["-NoLogo".into()]),
    };
    Options {
        working_directory: Some(carpeta.into()),
        ..con_programa(&programa, args, env)
    }
}

pub fn con_programa(programa: &str, args: Vec<String>, env: HashMap<String, String>) -> Options {
    Options {
        shell: Some(Shell::new(programa.into(), args)),
        env,
        escape_args: true,
        ..Default::default()
    }
}

/// Lo que en los otros sistemas saca `env -u` al abrir cada shell. Acá se saca de esta ventana, al arrancar.
pub fn limpiar_entorno() {
    let sobran = std::env::vars_os()
        .filter_map(|(k, _)| k.into_string().ok())
        .filter(|k| super::sobra(k));
    for k in sobran.collect::<Vec<_>>() {
        // SAFETY: en Windows el sistema protege el entorno y se puede cambiar en cualquier momento (documentación de remove_var).
        unsafe { std::env::remove_var(k) }
    }
}
