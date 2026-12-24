//! Los modelos de una cuenta y cuánto se puede regular su esfuerzo. Lo usan la sesión nueva y el chat.
use gpui::SharedString;
use serde::Deserialize;

use crate::{deslizador::Parada, selector::Opcion};

const NIVELES: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];

#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct Catalogo {
    current: String,
    models: Vec<Modelo>,
}

#[derive(Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Modelo {
    value: String,
    label: String,
    description: String,
    efforts: Vec<String>,
    default_effort: String,
}

pub struct Esfuerzos {
    pub paradas: Vec<Parada>,
    pub regulable: bool,
    pub base: SharedString, // el que usa el modelo si no se elige ninguno
}

impl Catalogo {
    /// Los modelos para un selector; el primero es no elegir ninguno.
    pub fn opciones(&self) -> Vec<Opcion> {
        let actual = self.models.iter().find(|m| m.value == self.current);
        let defecto = actual.map_or(tr!("Por defecto").into(), |m| trf!("Por defecto ({})", "Default ({})", m.label));
        let propios = self.models.iter().filter(|m| !m.value.is_empty());
        let mut o = vec![Opcion::new("", &defecto)];
        o.extend(propios.map(|m| Opcion::new(&m.value, &m.label).detalle(&m.description)));
        o
    }

    pub fn nombre(&self, modelo: &str) -> Option<&str> {
        self.models.iter().find(|m| m.value == modelo).map(|m| m.label.as_str())
    }

    /// El que usa la cuenta si la sesión no elige ninguno.
    pub fn de_la_cuenta(&self) -> Option<&str> {
        self.nombre(&self.current)
    }

    pub fn esfuerzos(&self, modelo: &str) -> Esfuerzos {
        let elegido = if modelo.is_empty() { &self.current } else { modelo };
        let m = self.models.iter().find(|m| m.value == elegido);
        let propios: Vec<String> = m.map(|m| m.efforts.clone()).unwrap_or_default();
        let regulable = !propios.is_empty();
        // Sin niveles se ven los de siempre, apagados: el control no cambia de forma con el modelo.
        let niveles = if regulable { propios } else { NIVELES.map(String::from).to_vec() };
        let mut paradas = vec![Parada {
            valor: String::new(),
            texto: tr!("defecto", "default").into(),
        }];
        paradas.extend(niveles.into_iter().map(|n| Parada {
            texto: nivel(&n).to_string().into(),
            valor: n,
        }));
        Esfuerzos {
            paradas,
            regulable,
            base: m.map(|m| nivel(&m.default_effort).to_string()).unwrap_or_default().into(),
        }
    }
}

fn nivel(e: &str) -> &str {
    match e {
        "low" => tr!("bajo"),
        "medium" => tr!("medio"),
        "high" => tr!("alto"),
        "xhigh" => tr!("muy alto"),
        "max" => tr!("máximo"),
        otro => otro,
    }
}

/// Como valor elegido va con mayúscula, igual que en los selectores.
pub fn nombre_nivel(e: &str) -> String {
    let mut letras = nivel(e).chars();
    letras.next().map_or(String::new(), |p| p.to_uppercase().chain(letras).collect())
}
