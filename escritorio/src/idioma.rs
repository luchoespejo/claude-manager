//! El idioma de la ventana. En el código los textos están en español, y el inglés sale de `recursos/en.json`, con el texto en español
//! como clave: así se lee qué dice cada pantalla sin ir a buscarlo a otro lado, y un texto sin traducir se ve en español y no roto.
//!
//! - `tr!("Guardar")` para los fijos. Las tablas `const` se escriben en español y se traducen al dibujarlas, con `tr!(nombre)`.
//! - `trf!("hace {m} min", "{m} min ago")` para los que llevan datos: van los dos juntos para que el compilador revise los argumentos.
//!
//! Lo que escribe la persona (nombres de sesiones, ramas, tarjetas) no pasa por acá.
use std::{
    collections::HashMap,
    sync::{
        LazyLock,
        atomic::{AtomicBool, Ordering},
    },
};

/// Arranca en español para que los tests no dependan de la máquina. `poner` elige el que corresponde al abrir la ventana.
static INGLES: AtomicBool = AtomicBool::new(false);
static CATALOGO: LazyLock<HashMap<String, String>> =
    LazyLock::new(|| serde_json::from_str(include_str!("../recursos/en.json")).unwrap_or_default());

pub fn ingles() -> bool {
    INGLES.load(Ordering::Relaxed)
}

/// Como se lo nombra al servidor, que contesta en el mismo.
pub fn codigo() -> &'static str {
    if ingles() { "en" } else { "es" }
}

/// Lo elegido en Ajustes: «es», «en», o nada para seguir al sistema.
pub fn poner(elegido: &str) {
    INGLES.store(es_ingles(elegido, sys_locale::get_locale().as_deref()), Ordering::Relaxed);
}

/// Sin elegir, español si el sistema está en español e inglés en cualquier otro caso.
fn es_ingles(elegido: &str, sistema: Option<&str>) -> bool {
    match elegido {
        "es" => false,
        "en" => true,
        _ => !sistema.is_some_and(|s| s.to_lowercase().starts_with("es")),
    }
}

pub fn tr(es: &'static str) -> &'static str {
    if ingles() { en(es) } else { es }
}

fn en(es: &'static str) -> &'static str {
    CATALOGO.get(es).map_or(es, String::as_str)
}

/// Un número con decimales: con coma en español y con punto en inglés.
pub fn decimal(n: f64, decimales: usize) -> String {
    let s = format!("{n:.decimales$}");
    if ingles() { s } else { s.replace('.', ",") }
}

/// Un texto fijo. Con dos argumentos lleva su propio inglés: para una palabra que se traduce distinto según dónde esté.
macro_rules! tr {
    ($es:literal, $en:literal) => {
        if $crate::idioma::ingles() { $en } else { $es }
    };
    ($es:expr) => {
        $crate::idioma::tr($es)
    };
}

/// Un texto con datos, en los dos idiomas. Los argumentos son los de `format!`.
macro_rules! trf {
    ($es:literal, $en:literal $(, $($a:tt)*)?) => {
        if $crate::idioma::ingles() { format!($en $(, $($a)*)?) } else { format!($es $(, $($a)*)?) }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sigue_al_sistema_salvo_que_se_elija() {
        for (elegido, sistema, ingles) in [
            ("", Some("es_AR.UTF-8"), false),
            ("", Some("es-MX"), false),
            ("", Some("en-US"), true),
            ("", Some("pt-BR"), true),
            ("", None, true),
            ("es", Some("en-US"), false),
            ("en", Some("es-AR"), true),
        ] {
            assert_eq!(es_ingles(elegido, sistema), ingles, "{elegido:?} con {sistema:?}");
        }
    }

    /// Lo que se escribe igual en los dos idiomas, o no se le muestra a nadie.
    const IGUALES: &[&str] = &[
        "Español",
        "Rosé Pine",
        r#"\"0O 1lI {} => != áéñ\""#,
        "método sin usar: {otro}",
        // Las prioridades de Jira y un aviso del servidor: se comparan, no se muestran.
        "más alta",
        "crítica",
        "más baja",
        "sin aplicar",
    ];

    /// Los textos entre comillas de un archivo, sin comentarios ni tests, con el código que tienen antes.
    fn textos(codigo: &str) -> Vec<(&str, &str)> {
        let codigo = codigo.split("\n#[cfg(test)]\nmod ").next().unwrap_or_default();
        let (b, mut i, mut v) = (codigo.as_bytes(), 0, vec![]);
        while i < b.len() {
            match b[i] {
                b'/' if b.get(i + 1) == Some(&b'/') => i += codigo[i..].find('\n').unwrap_or(codigo.len() - i),
                b'\'' if b.get(i + 1) == Some(&b'\\') => i += 4,
                b'\'' if b.get(i + 2) == Some(&b'\'') => i += 3,
                b'"' => {
                    let desde = i + 1;
                    i = desde;
                    while b[i] != b'"' {
                        i += if b[i] == b'\\' { 2 } else { 1 };
                    }
                    v.push((&codigo[..desde - 1], &codigo[desde..i]));
                    i += 1;
                }
                _ => i += 1,
            }
        }
        v
    }

    fn parece_castellano(t: &str) -> bool {
        const SENAS: [&str; 14] = [
            "de", "la", "el", "los", "las", "que", "una", "en", "se", "por", "con", "sin", "para", "del",
        ];
        t.contains(['á', 'é', 'í', 'ó', 'ú', 'ñ', '¿', '«'])
            || (t.contains(' ') && t.split(' ').any(|p| SENAS.contains(&p.to_lowercase().as_str())))
    }

    fn revisar(carpeta: &std::path::Path, faltan: &mut Vec<String>) {
        for e in std::fs::read_dir(carpeta).unwrap().flatten() {
            let (ruta, nombre) = (e.path(), e.file_name().to_string_lossy().into_owned());
            if ruta.is_dir() {
                revisar(&ruta, faltan);
                continue;
            }
            if nombre == "idioma.rs" || !nombre.ends_with(".rs") {
                continue;
            }
            let codigo = std::fs::read_to_string(&ruta).unwrap();
            for (antes, t) in textos(&codigo) {
                let antes = antes.trim_end();
                let limpio = t.replace("\\\"", "\"").replace("\\n", "\n");
                let esta = CATALOGO.contains_key(&limpio) || IGUALES.contains(&t);
                // En `trf!` y en el `tr!` de dos textos el inglés va al lado. Lo de `reason` y `expect` lo lee quien programa.
                let aparte = ["trf!(", "println!(", "reason =", ".expect("].iter().any(|x| antes.ends_with(x));
                let con_ingles = antes.ends_with("tr!(")
                    && codigo[antes.len()..]
                        .trim_start()
                        .get(t.len() + 2..)
                        .is_some_and(|r| r.trim_start().starts_with(','));
                let hace_falta = (antes.ends_with("tr!(") && !antes.ends_with("_str!(")) || parece_castellano(t);
                if hace_falta && !esta && !aparte && !con_ingles {
                    faltan.push(format!("{nombre}: {t}"));
                }
            }
        }
    }

    /// Un texto nuevo sin inglés se ve en castellano en la ventana en inglés. Se arregla con `tr!` y su entrada en `en.json`, o con `trf!`.
    #[test]
    #[cfg_attr(windows, ignore = "lee el código fuente, y a Windows va solo el programa de los tests")]
    fn todos_los_textos_tienen_ingles() {
        let mut faltan = vec![];
        revisar(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut faltan);
        assert!(faltan.is_empty(), "sin inglés:\n{}", faltan.join("\n"));
    }
}
