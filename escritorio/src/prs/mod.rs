//! Los pull requests de GitHub: los de todos los repos (la bandeja) y lo que tienen en común con los de la carpeta de una sesión.
//! Solo leen; comentar, aprobar y mergear pasan por la ventana, que muestra antes el texto exacto.
mod bandeja;
pub mod repos;

use gpui::{Hsla, SharedString};
use serde::{Deserialize, Serialize};

pub use self::bandeja::{Bandeja, Costumbre};
use crate::{api::nulo, tema::Tema};

#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Pr {
    pub repo: String, // dueño/nombre
    pub owner: String,
    pub number: u64,
    pub title: String,
    pub url: String,
    pub author: String,
    pub head: String,
    pub base: String,
    pub draft: bool,
    pub review: String,    // approved | changes | required | ""
    pub checks: String,    // success | failure | pending | none
    pub mergeable: String, // yes | conflicts | unknown
    pub additions: i64,
    pub deletions: i64,
    pub updated: String,
    #[serde(deserialize_with = "nulo")]
    pub assignees: Vec<Persona>,
    #[serde(deserialize_with = "nulo")]
    pub reviewers: Vec<Persona>,
    #[serde(deserialize_with = "nulo")]
    pub labels: Vec<Etiqueta>,
    pub to_review: bool,
    pub assigned: bool,
    pub mine: bool,
}

#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Persona {
    pub login: String,
    pub name: String,
    pub team: bool,
    pub state: String, // de un revisor: pending | approved | changes | commented | dismissed
}

#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Etiqueta {
    pub name: String,
    pub color: String, // sin el #
}

/// Qué se ve de cada dueño. En `only`, solo sus repos de `allow`; en los demás, todo menos `repos`.
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Ocultos {
    #[serde(deserialize_with = "nulo")]
    pub owners: Vec<String>,
    #[serde(deserialize_with = "nulo")]
    pub repos: Vec<String>,
    #[serde(deserialize_with = "nulo")]
    pub only: Vec<String>,
    #[serde(deserialize_with = "nulo")]
    pub allow: Vec<String>,
}

/// Quién revisa: una sesión de Claude con este rol. Se configuran en Ajustes.
#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct Revisor {
    pub name: String,
    pub prompt: String,
    pub skill: String,
    pub profile: String,
    pub model: String,
    pub effort: String,
}

/// GitHub no distingue mayúsculas en los nombres.
pub fn esta(lista: &[String], x: &str) -> bool {
    lista.iter().any(|y| y.eq_ignore_ascii_case(x))
}

/// Lo agrega si no está; si está, lo saca.
pub fn alternar(lista: &mut Vec<String>, x: &str) {
    if esta(lista, x) {
        lista.retain(|y| !y.eq_ignore_ascii_case(x));
    } else {
        lista.push(x.into());
    }
}

impl Ocultos {
    /// En un dueño «solo los tildados» es destildarlo; en los demás, sumarlo a los ocultos.
    pub fn ocultar(&mut self, repo: &str) {
        let dueno = repo.split('/').next().unwrap_or_default();
        if esta(&self.only, dueno) {
            self.allow.retain(|r| !r.eq_ignore_ascii_case(repo));
        } else if !esta(&self.repos, repo) {
            self.repos.push(repo.into());
        }
    }
}

const REGLA: &str = "Regla: no publiques nada en GitHub (comentarios, aprobación, pedido de cambios ni merge) sin mostrarme antes el texto exacto y esperar mi OK.";

impl Revisor {
    /// Sin ninguno configurado igual se puede revisar.
    pub fn estandar() -> Self {
        Self {
            name: tr!("Revisión estándar").into(),
            skill: "/review-pr".into(),
            ..Default::default()
        }
    }

    /// El primer mensaje. La skill va adelante: Claude Code la toma como comando solo si el mensaje empieza con ella.
    pub fn mensaje(&self, p: &Pr) -> String {
        let pedido = match self.skill.as_str() {
            "" => trf!("Revisá el pull request {}", "Review pull request {}", p.url),
            s => format!("{s} {}", p.url),
        };
        let cual = trf!(
            "PR: {} #{} · «{}» ({} → {}), de {}.",
            "PR: {} #{} · “{}” ({} → {}), by {}.",
            p.repo,
            p.number,
            p.title,
            p.head,
            p.base,
            p.author
        );
        let partes = [pedido.as_str(), self.prompt.trim(), &cual, tr!(REGLA)];
        partes.into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join("\n\n")
    }
}

impl Pr {
    pub fn clave(&self) -> String {
        format!("{}#{}", self.repo, self.number)
    }

    /// La ruta de este PR en el servidor. El repo ya viene validado como dueño/nombre.
    pub fn ruta(&self) -> String {
        let (d, r) = self.repo.split_once('/').unwrap_or_default();
        format!("/api/prs/{}/{}/{}", crate::api::codificar(d), crate::api::codificar(r), self.number)
    }

    /// Lo que impide mergear sin ninguna duda. Las reglas de la rama las hace cumplir GitHub.
    pub fn traba(&self) -> Option<String> {
        if self.draft {
            return Some(tr!("Es un borrador: pasalo a «listo para revisar» en GitHub antes de mergear.").into());
        }
        (self.mergeable == "conflicts").then(|| {
            trf!(
                "Tiene conflictos con {}: hay que resolverlos antes.",
                "It has conflicts with {}: resolve them first.",
                self.base
            )
        })
    }

    /// Lo que conviene saber antes de mergear.
    pub fn reparos(&self) -> Vec<&'static str> {
        let checks = match self.checks.as_str() {
            "failure" => Some(tr!("Los checks fallan.")),
            "pending" => Some(tr!("Hay checks todavía en curso.")),
            _ => None,
        };
        let revision = match self.review.as_str() {
            "changes" => Some(tr!("Alguien pidió cambios.")),
            "approved" => None,
            _ => Some(tr!("No tiene una aprobación.")),
        };
        checks.into_iter().chain(revision).collect()
    }
}

/// Icono, palabra y color de los checks.
pub fn checks(c: &str, t: &Tema) -> Option<(&'static str, &'static str, Hsla)> {
    match c {
        "success" => Some(("tilde", tr!("Pasan"), t.bien)),
        "failure" => Some(("cerrar", tr!("Fallan"), t.mal)),
        "pending" => Some(("reloj", tr!("En curso"), t.aviso)),
        _ => None,
    }
}

/// Lo que se dice de un PR en pocas palabras: borrador, en qué anda la revisión, conflictos.
pub fn estados(borrador: bool, revision: &str, conflictos: bool, t: &Tema) -> Vec<(SharedString, Hsla)> {
    let mut v = vec![];
    if borrador {
        v.push((tr!("Borrador").into(), t.apagado));
    }
    match revision {
        "approved" => v.push((tr!("Aprobado").into(), t.bien)),
        "changes" => v.push((tr!("Cambios pedidos").into(), t.mal)),
        "required" => v.push((tr!("Falta revisión").into(), t.aviso)),
        _ => {}
    }
    if conflictos {
        v.push((tr!("Conflictos").into(), t.mal));
    }
    v
}

/// En qué quedó un revisor.
pub fn decision(estado: &str, t: &Tema) -> (&'static str, Hsla) {
    match estado {
        "pending" => (tr!("pendiente", "pending"), t.aviso),
        "approved" => (tr!("aprobó"), t.bien),
        "changes" => (tr!("pidió cambios"), t.mal),
        "commented" => (tr!("comentó"), t.acento),
        "dismissed" => (tr!("descartada", "dismissed"), t.apagado),
        _ => ("", t.apagado),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pr() -> Pr {
        serde_json::from_str(
            r#"{"repo":"acme/web","owner":"acme","number":7,"title":"Arregla el login","url":"https://github.com/acme/web/pull/7",
            "author":"ana","head":"fix/login","base":"main","checks":"failure","review":"","mergeable":"yes","reviewers":null,"toReview":true}"#,
        )
        .unwrap()
    }

    #[test]
    fn el_mensaje_empieza_con_la_skill_y_termina_con_la_regla() {
        let m = Revisor::estandar().mensaje(&pr());
        assert!(m.starts_with(
            "/review-pr https://github.com/acme/web/pull/7\n\nPR: acme/web #7 · «Arregla el login» (fix/login → main), de ana."
        ));
        assert!(m.ends_with(REGLA));
        let r = Revisor {
            prompt: "Mirá los tests.".into(),
            ..Default::default()
        };
        assert!(
            r.mensaje(&pr())
                .starts_with("Revisá el pull request https://github.com/acme/web/pull/7\n\nMirá los tests.\n\nPR:")
        );
    }

    #[test]
    fn dice_que_traba_un_merge_y_que_solo_se_avisa() {
        let mut p = pr();
        assert!(p.to_review && p.reviewers.is_empty());
        assert_eq!(p.traba(), None);
        assert_eq!(p.reparos(), ["Los checks fallan.", "No tiene una aprobación."]);
        p.mergeable = "conflicts".into();
        assert!(p.traba().unwrap().contains("conflictos con main"));
        p.draft = true;
        assert!(p.traba().unwrap().contains("borrador"));
    }

    #[test]
    fn ocultar_un_repo_depende_del_modo_del_dueno() {
        let mut o = Ocultos {
            only: vec!["Acme".into()],
            allow: vec!["acme/Web".into(), "acme/api".into()],
            ..Default::default()
        };
        o.ocultar("acme/web");
        o.ocultar("yo/notas");
        assert_eq!((o.allow, o.repos), (vec!["acme/api".to_string()], vec!["yo/notas".to_string()]));
    }
}
