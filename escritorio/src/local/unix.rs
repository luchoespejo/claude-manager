//! El shell en Linux y macOS: el pty es un archivo y avisa solo cuando hay algo para leer.
use std::{collections::HashMap, fs::File, sync::Mutex};

use alacritty_terminal::{
    event::{OnResize, WindowSize},
    tty::{Options, Pty, Shell},
};
use anyhow::Result;
use futures::{AsyncReadExt, AsyncWriteExt};
use smol::Async;

pub struct Canal<'a> {
    pty: Mutex<&'a mut Pty>,
    lee: Async<File>,
    escribe: Async<File>,
}

impl<'a> Canal<'a> {
    pub fn new(pty: &'a mut Pty) -> Result<Self> {
        let (lee, escribe) = (Async::new(pty.file().try_clone()?)?, Async::new(pty.file().try_clone()?)?);
        Ok(Self {
            pty: Mutex::new(pty),
            lee,
            escribe,
        })
    }

    /// Cero es el final. Cuando el shell termina, leer da error (EIO) en vez de cero: también es el final normal.
    pub async fn leer(&self, b: &mut [u8]) -> usize {
        (&self.lee).read(b).await.unwrap_or(0)
    }

    pub async fn escribir(&self, d: &[u8]) -> Result<()> {
        Ok((&self.escribe).write_all(d).await?)
    }

    pub fn medir(&self, m: WindowSize) {
        super::tomar(&self.pty).on_resize(m);
    }
}

pub fn opciones(carpeta: &str, env: HashMap<String, String>) -> Options {
    let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".into());
    // El entorno del Pty solo deja agregar variables; para sacar hay que pasar por `env -u`.
    let sacar = std::env::vars_os()
        .filter_map(|(k, _)| k.into_string().ok())
        .filter(|k| super::sobra(k));
    let args = sacar.flat_map(|k| ["-u".into(), k]).chain([shell]).collect();
    Options {
        shell: Some(Shell::new("env".into(), args)),
        working_directory: Some(carpeta.into()),
        env,
        ..Default::default()
    }
}

pub fn con_programa(programa: &str, args: Vec<String>, env: HashMap<String, String>) -> Options {
    Options {
        shell: Some(Shell::new(programa.into(), args)),
        env,
        ..Default::default()
    }
}
