//! Una sesión que se abre para algo concreto (revisar un pull request, trabajar una tarjeta de Jira): se elige la carpeta igual que
//! siempre y ya viene con su primer mensaje, que se puede corregir antes.
use serde_json::{Value, json};

#[derive(Clone, Default)]
pub struct Encargo {
    pub titulo: String,
    pub ruta: String,    // a dónde se manda, en lugar de /api/sessions
    pub clave: String,   // con qué se recuerda la carpeta que se use
    pub carpeta: String, // la de partida; vacía, la que corresponda
    pub nombre: String,
    pub mensaje: String,
    pub cuenta: String, // vacía: la de la carpeta
    pub modelo: String,
    pub esfuerzo: String,
    pub tarjeta: Option<Tarjeta>,
}

/// Lo propio de una tarjeta: además de la sesión puede crear la rama.
#[derive(Clone, Default)]
pub struct Tarjeta {
    pub cuenta: String,
    pub clave: String,
    pub rama: String, // la sugerida
}

/// Los nombres de sesión que acepta el servidor no pasan de 60 letras.
pub fn recortar(nombre: &str) -> String {
    nombre.chars().take(60).collect()
}

/// Lo que se eligió en el formulario.
pub struct Elegido {
    pub workspace: String,
    pub carpeta: String,
    pub cuenta: String,
    pub nombre: String,
    pub modelo: String,
    pub esfuerzo: String,
    pub mensaje: String,
    pub rama: Option<(String, String)>, // la nueva y desde cuál; None: se sigue en la que está
}

impl Encargo {
    pub fn cuerpo(&self, e: Elegido) -> Value {
        let mut c = json!({
            "workspace": e.workspace,
            "cwd": e.carpeta,
            "profile": e.cuenta,
            "name": e.nombre,
            "prompt": e.mensaje,
        });
        match &self.tarjeta {
            None => {
                c["model"] = e.modelo.into();
                c["effort"] = e.esfuerzo.into();
            }
            Some(t) => {
                c["account"] = t.cuenta.clone().into();
                c["key"] = t.clave.clone().into();
                c["createBranch"] = e.rama.is_some().into();
                let (rama, base) = e.rama.unwrap_or_default();
                c["branch"] = rama.into();
                c["base"] = base.into();
            }
        }
        c
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn elegido(rama: Option<(String, String)>) -> Elegido {
        Elegido {
            workspace: "w".into(),
            carpeta: "~/a".into(),
            cuenta: "c".into(),
            nombre: "n".into(),
            modelo: "opus".into(),
            esfuerzo: "high".into(),
            mensaje: "hola".into(),
            rama,
        }
    }

    #[test]
    fn cada_encargo_manda_solo_lo_que_su_ruta_entiende() {
        let pr = Encargo::default().cuerpo(elegido(None));
        assert_eq!(
            (&pr["model"], &pr["effort"], &pr["key"]),
            (&json!("opus"), &json!("high"), &Value::Null)
        );
        let t = Encargo {
            tarjeta: Some(Tarjeta {
                cuenta: "j1".into(),
                clave: "AB-1".into(),
                rama: String::new(),
            }),
            ..Default::default()
        };
        let sigue = t.cuerpo(elegido(None));
        assert_eq!(
            (&sigue["createBranch"], &sigue["branch"], &sigue["model"]),
            (&json!(false), &json!(""), &Value::Null)
        );
        let crea = t.cuerpo(elegido(Some(("feat/AB-1".into(), "main".into()))));
        assert_eq!(
            (&crea["createBranch"], &crea["branch"], &crea["base"]),
            (&json!(true), &json!("feat/AB-1"), &json!("main"))
        );
    }
}
