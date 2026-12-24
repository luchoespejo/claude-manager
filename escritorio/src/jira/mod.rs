//! Las tarjetas de Jira. Cada cuenta tiene su pantalla (`panel.rs`); acá están los tipos y las reglas de cómo se leen.
mod cuadros;
pub mod panel;
mod sprint;
mod tablero;
pub mod vincular;

use std::collections::HashMap;

use gpui::Hsla;
use serde::{Deserialize, Serialize};

use crate::{api::nulo, tema::Tema};

#[derive(Clone, Default, PartialEq, Debug, Deserialize)]
#[serde(default)]
pub struct Cuenta {
    pub id: String,
    pub name: String,
    pub color: String,
    pub site: String,
    #[serde(deserialize_with = "nulo")]
    pub workspaces: Vec<String>, // dónde se usa
}

#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Tarjeta {
    pub key: String,
    pub summary: String,
    pub status: String,
    pub category: String, // todo | doing | done
    pub priority: String,
    #[serde(rename = "type")]
    pub tipo: String,
    pub project: String,
    pub project_name: String,
    pub updated: i64, // milisegundos, como todas las fechas de acá
    pub status_changed: i64,
    pub url: String,
    pub assignee: String,
    #[serde(deserialize_with = "nulo")]
    pub labels: Vec<String>,
}

#[derive(Clone, Default, Debug, Deserialize)]
#[serde(default)]
pub struct Detalle {
    #[serde(flatten)]
    pub tarjeta: Tarjeta,
    pub description: String,
    pub branch: String, // la rama que sugiere el servidor
    pub prompt: String, // el primer mensaje para trabajarla
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Tarjetas {
    #[serde(deserialize_with = "nulo")]
    pub issues: Vec<Tarjeta>,
    pub fetched_at: i64,
    pub error: String,
}

/// Algo que pasó en Jira mientras no se miraba.
#[derive(Clone, Default, PartialEq, Debug, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Novedad {
    pub id: String,
    pub account: String,
    pub account_name: String,
    pub kind: String, // assigned | status | removed | mention
    pub key: String,
    pub summary: String,
    pub from: String,
    pub to: String,
    pub url: String,
    pub at: i64,
    pub seen: bool,
}

/// Un cambio de estado que Jira permite desde donde está la tarjeta.
#[derive(Clone, Default, PartialEq, Debug, Deserialize)]
#[serde(default)]
pub struct Paso {
    pub id: String,
    pub name: String,
    pub to: String,
    pub category: String,
}

#[derive(Clone, Default, PartialEq, Debug, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Persona {
    pub account_id: String,
    pub name: String,
}

/// Una sesión que trabaja con una tarjeta.
#[derive(Clone, PartialEq, Debug)]
pub struct Vinculada {
    pub clave: String,
    pub sesion: String,
    pub nombre: String,
}

/// Cómo se mira cada cuenta. Es de esta máquina.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Costumbre {
    pub filtro: String,
    pub sprint: bool,
    pub orden: Vec<String>, // de los estados, si se cambió
    pub vista: Vista,
    pub mirada: String, // del sprint: panorama | ritmo | equipo
    pub sin_subtareas: bool,
    pub cual_sprint: i64, // si hay varios abiertos
}
impl Default for Costumbre {
    fn default() -> Self {
        Self {
            filtro: "assigned".into(),
            sprint: false,
            orden: vec![],
            vista: Vista::Lista,
            mirada: String::new(),
            sin_subtareas: false,
            cual_sprint: 0,
        }
    }
}

impl Costumbre {
    pub fn mirada(&self) -> &str {
        if self.mirada.is_empty() { "panorama" } else { &self.mirada }
    }
}

#[derive(Clone, Copy, Default, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Vista {
    #[default]
    Lista,
    Tablero,
    Sprint,
}

impl Tarjeta {
    pub fn tinta(&self, t: &Tema) -> Hsla {
        de_etapa(&self.category, t)
    }

    pub fn quien(&self) -> &str {
        if self.assignee.is_empty() {
            tr!("Sin asignar")
        } else {
            &self.assignee
        }
    }

    pub fn proyecto(&self) -> &str {
        if self.project_name.is_empty() {
            &self.project
        } else {
            &self.project_name
        }
    }
}

impl Detalle {
    pub fn texto(&self) -> String {
        match self.description.trim() {
            "" => tr!("Sin descripción.").into(),
            t => t.into(),
        }
    }
}

/// La primera clave de tarjeta que aparece en un texto: «WEB-12 · Arreglar» nombra a WEB-12.
pub fn clave_en(texto: &str) -> Option<String> {
    texto
        .split(|c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '_')
        .find_map(|p| {
            let (proyecto, resto) = p.split_once('-')?;
            let numero: String = resto.chars().take_while(char::is_ascii_digit).collect();
            let bien = proyecto.len() > 1
                && proyecto.starts_with(|c: char| c.is_ascii_uppercase())
                && proyecto.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_');
            (bien && !numero.is_empty()).then(|| format!("{proyecto}-{numero}"))
        })
}

/// Un cambio hecho desde esta ventana.
pub struct Propio {
    pub cuenta: String,
    pub clave: String,
    pub quedo: String, // el estado o la persona que se eligió
    pub cuando: i64,   // segundos
}

impl Propio {
    pub const DURA: i64 = 5 * 60;

    /// El servidor avisa de todo lo que cambia, también de esto, que ya se sabe. Si además lo movió otra persona, esa sí es novedad.
    pub fn explica(&self, n: &Novedad) -> bool {
        let suya = self.cuenta == n.account && self.clave == n.key && (n.at / 1000 - self.cuando).abs() < Self::DURA;
        suya && (n.kind == "removed" || n.kind == "status" && n.to == self.quedo)
    }
}

impl Novedad {
    pub fn texto(&self) -> String {
        match self.kind.as_str() {
            "mention" => trf!(
                "{} te mencionó en {}",
                "{} mentioned you in {}",
                if self.from.is_empty() { tr!("Alguien") } else { &self.from },
                self.key
            ),
            "status" => trf!("{} pasó de «{}» a «{}»", "{} moved from “{}” to “{}”", self.key, self.from, self.to),
            "removed" => trf!("Te sacaron {}", "{} was taken off you", self.key),
            _ => trf!("Te asignaron {}", "{} was assigned to you", self.key),
        }
    }
}

/// El color de un estado, según si es por hacer, en curso o hecho.
pub fn de_etapa(etapa: &str, t: &Tema) -> Hsla {
    match etapa {
        "doing" => t.acento,
        "done" => t.bien,
        _ => t.apagado,
    }
}

/// Alta, media o baja, venga en español o en inglés. Un nombre que cada empresa inventó no tiene color.
pub fn urgencia(prioridad: &str, t: &Tema) -> Hsla {
    match prioridad.to_lowercase().as_str() {
        "highest" | "blocker" | "critical" | "high" | "major" | "más alta" | "mas alta" | "muy alta" | "alta" | "crítica" | "critica"
        | "bloqueante" => t.mal,
        "medium" | "normal" | "media" => t.aviso,
        "low" | "minor" | "lowest" | "trivial" | "baja" | "más baja" | "mas baja" | "muy baja" => t.acento,
        _ => t.apagado,
    }
}

/// Los estados con el lugar de sus tarjetas. Primero en el orden que se eligió; los demás, de por hacer a hecho y por nombre.
pub fn por_estado<'a>(tarjetas: &'a [Tarjeta], orden: &[String]) -> Vec<(&'a Tarjeta, Vec<usize>)> {
    let mut v: Vec<(&Tarjeta, Vec<usize>)> = vec![];
    let mut donde: HashMap<&str, usize> = HashMap::new();
    for (i, x) in tarjetas.iter().enumerate() {
        let n = *donde.entry(&x.status).or_insert(v.len());
        if n == v.len() {
            v.push((x, vec![]));
        }
        v[n].1.push(i);
    }
    v.sort_by_key(|(x, _)| {
        let elegido = orden.iter().position(|o| *o == x.status).unwrap_or(usize::MAX);
        let etapa = ["todo", "doing", "done"].iter().position(|c| *c == x.category).unwrap_or(3);
        (elegido, etapa, x.status.to_lowercase())
    });
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn en(status: &str, category: &str) -> Tarjeta {
        Tarjeta {
            status: status.into(),
            category: category.into(),
            ..Default::default()
        }
    }

    #[test]
    fn los_estados_van_en_el_orden_elegido_y_despues_por_etapa() {
        let v = [
            en("Hecho", "done"),
            en("Revisión", "doing"),
            en("Por hacer", "todo"),
            en("En curso", "doing"),
            en("Hecho", "done"),
        ];
        let ver = |orden: &[String]| {
            let g = por_estado(&v, orden);
            g.iter().map(|(x, i)| (x.status.clone(), i.clone())).collect::<Vec<_>>()
        };
        let e = |s: &str, i: &[usize]| (s.to_string(), i.to_vec());
        assert_eq!(
            ver(&[]),
            [e("Por hacer", &[2]), e("En curso", &[3]), e("Revisión", &[1]), e("Hecho", &[0, 4])]
        );
        assert_eq!(
            ver(&["Hecho".into(), "Revisión".into()])[..2],
            [e("Hecho", &[0, 4]), e("Revisión", &[1])]
        );
    }

    #[test]
    fn lee_a_quien_y_a_donde_se_puede_pasar() {
        let p: Vec<Paso> = serde_json::from_str(r#"[{"id":"31","name":"Terminar","to":"Hecho","category":"done"}]"#).unwrap();
        assert_eq!(
            (p[0].id.as_str(), p[0].to.as_str(), p[0].category.as_str()),
            ("31", "Hecho", "done")
        );
        let q: Vec<Persona> = serde_json::from_str(r#"[{"accountId":"5b:1","name":"Ana"}]"#).unwrap();
        assert_eq!((q[0].account_id.as_str(), q[0].name.as_str()), ("5b:1", "Ana"));
    }

    #[test]
    fn lo_que_cambio_uno_no_es_novedad() {
        let p = Propio {
            cuenta: "a".into(),
            clave: "WEB-1".into(),
            quedo: "Hecho".into(),
            cuando: 1000,
        };
        let n = |kind: &str, to: &str, at: i64| Novedad {
            account: "a".into(),
            key: "WEB-1".into(),
            kind: kind.into(),
            to: to.into(),
            at,
            ..Default::default()
        };
        assert!(p.explica(&n("status", "Hecho", 1_030_000)) && p.explica(&n("removed", "", 1_030_000)));
        assert!(!p.explica(&n("status", "En curso", 1_030_000)), "lo movió otra persona");
        assert!(!p.explica(&n("status", "Hecho", 9_000_000)), "es de mucho después");
        assert!(!p.explica(&n("mention", "", 1_030_000)));
    }

    #[test]
    fn encuentra_la_clave_en_un_titulo() {
        let c = |t: &str| clave_en(t);
        assert_eq!(c("WEB-12 · Arreglar el login").as_deref(), Some("WEB-12"));
        assert_eq!(c("fix/IA_2-628-entidad").as_deref(), Some("IA_2-628"));
        assert_eq!((c("PR #128 · web"), c("A-1"), c("claude-3"), c("WEB-")), (None, None, None, None));
    }

    #[test]
    fn lee_lo_que_manda_el_servidor() {
        let j = r#"{"key":"WEB-1","summary":"x","type":"Bug","projectName":"Asistente","statusChanged":5,"labels":null,
            "description":"hola","assigneeId":"1","branch":"fix/WEB-1","prompt":"p"}"#;
        let d: Detalle = serde_json::from_str(j).unwrap();
        assert_eq!(
            (d.tarjeta.tipo.as_str(), d.tarjeta.proyecto(), d.tarjeta.quien()),
            ("Bug", "Asistente", "Sin asignar")
        );
        assert_eq!((d.tarjeta.status_changed, d.description.as_str()), (5, "hola"));
        assert_eq!((d.branch.as_str(), d.prompt.as_str()), ("fix/WEB-1", "p"));
    }
}
