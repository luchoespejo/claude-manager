//! Lo que la ventana recuerda de una vez a la otra: anchos, qué está a la vista y lo que quedó a medio escribir.
use std::{collections::HashMap, path::PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::json;

use super::{ALTO, ANCHO, lateral::ANCHO_DERECHO};
use crate::{derecho::Pestana, jira as tarjetas, nueva::Costumbre, prs as github, remoto};

/// Cómo quedó acomodada la ventana. Es de esta máquina: no va a los ajustes del servidor.
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Acomodo {
    pub(super) ancho: f32,
    pub(super) oculto: bool,
    pub(super) costumbre: Option<Costumbre>,
    pub(super) alto: f32,      // de la terminal de abajo
    pub(super) filtro: String, // qué sesiones muestra la lista: todas | activas | inactivas
    pub(super) cuenta: String, // cómo se muestra la cuenta: inicial | punto | nombre
    pub(super) letra_chat: f32,
    pub(super) ancho_chat: f32,
    pub(super) ancho_derecho: f32,
    pub(super) sin_derecho: bool,
    pub(super) pestana: Pestana,
    pub(super) borradores: HashMap<String, String>, // mensajes de commit a medio escribir, por repo
    pub(super) mensajes: HashMap<String, String>,   // los del chat a medio escribir, por sesión
    pub(super) bandeja: github::Costumbre,
    pub(super) jira: HashMap<String, tarjetas::Costumbre>, // por cuenta
    pub(super) carpetas: HashMap<String, String>,          // dónde se trabajó la última vez cada repo o proyecto de Jira
    pub(super) grilla: bool,
    pub(super) celdas: Vec<String>, // las sesiones de la grilla, en orden
}
impl Default for Acomodo {
    fn default() -> Self {
        Self {
            ancho: ANCHO,
            oculto: false,
            costumbre: None,
            alto: ALTO,
            filtro: "todas".into(),
            cuenta: "inicial".into(),
            letra_chat: 0.,
            ancho_chat: 0.,
            ancho_derecho: ANCHO_DERECHO,
            sin_derecho: false,
            pestana: Pestana::default(),
            borradores: HashMap::new(),
            mensajes: HashMap::new(),
            bandeja: Default::default(),
            jira: HashMap::new(),
            carpetas: HashMap::new(),
            grilla: false,
            celdas: vec![],
        }
    }
}
/// Un archivo de esta ventana. Cada PC tiene los suyos: los borradores y las carpetas de una no son los de la otra.
pub fn archivo_propio(que: &str) -> Option<PathBuf> {
    let nombre = remoto::otra().map_or(format!("{que}.json"), |o| format!("{que}-{}.json", o.nombre));
    Some(crate::sistema::estado()?.join(nombre))
}

impl Acomodo {
    fn archivo() -> Option<PathBuf> {
        archivo_propio("ventana")
    }

    pub(super) fn leer() -> Self {
        let a: Self = Self::archivo()
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        Self {
            ancho: a.ancho.clamp(220., 560.),
            alto: a.alto.max(90.),
            ancho_derecho: a.ancho_derecho.clamp(340., 1200.),
            ..a
        }
    }

    /// Perder el ancho guardado no es grave: si no se puede escribir, se sigue.
    pub(super) fn guardar(&self) {
        if let Some(p) = Self::archivo() {
            p.parent().map(std::fs::create_dir_all);
            std::fs::write(&p, json!(self).to_string()).ok();
            // Tiene lo que se estaba escribiendo: no es para los demás usuarios de la máquina.
            #[cfg(unix)]
            std::fs::set_permissions(p, std::os::unix::fs::PermissionsExt::from_mode(0o600)).ok();
        }
    }
}
