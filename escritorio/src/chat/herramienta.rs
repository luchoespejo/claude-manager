//! Qué se muestra de una herramienta: el resumen de una línea, lo que se le pidió y lo que contestó.
use std::rc::Rc;

use serde_json::Value;

use super::reductor::Salida;
use crate::enlaces::Cosa;
use crate::escrito::{markdown::Hoja, texto::ENCABEZADO};

const RENGLONES: usize = 40;
const LETRAS: usize = 6000;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tono {
    Codigo,
    Menos,
    Mas,
    Salida,
}

pub struct Detalle {
    pub resumen: Rc<Hoja>,
    pub partes: Vec<(Tono, Rc<Hoja>)>,
    pub recortado: bool,
}

/// El principio de un texto largo. Una salida de miles de renglones traba la lectura, y casi nunca se lee entera.
pub fn recortar(texto: &str) -> Option<&str> {
    let por_renglon = texto.match_indices('\n').nth(RENGLONES).map(|(i, _)| i);
    let por_letra = texto.char_indices().nth(LETRAS).map(|(i, _)| i);
    let corte = [por_renglon, por_letra].into_iter().flatten().min()?;
    Some(&texto[..corte])
}

fn campo<'a>(e: &'a Value, k: &str) -> &'a str {
    e[k].as_str().unwrap_or_default()
}

fn resumen(nombre: &str, e: &Value) -> String {
    let t = match nombre {
        "Bash" => campo(e, "command").to_string(),
        "Read" | "Write" | "Edit" => campo(e, "file_path").to_string(),
        "Grep" | "Glob" => campo(e, "pattern").to_string(),
        "AskUserQuestion" => campo(&e["questions"][0], "question").to_string(),
        "Task" | "Agent" | "WebSearch" | "WebFetch" => ["description", "query", "url"].map(|k| campo(e, k)).concat(),
        _ if e.as_object().is_none_or(|o| o.is_empty()) => String::new(),
        _ => e.to_string().chars().take(120).collect(),
    };
    t.replace('\n', " ")
}

/// Lo que se le pide, ya en pedazos. Un Edit es un diff: lo que sale y lo que entra.
pub fn pedido(nombre: &str, e: &Value) -> Vec<(Tono, String)> {
    let con = |signo: &str, t: &str| t.split('\n').map(|l| format!("{signo} {l}")).collect::<Vec<_>>().join("\n");
    match nombre {
        "Edit" if e["old_string"].is_string() => {
            let viejo = campo(e, "old_string");
            let mut v = vec![];
            if !viejo.is_empty() {
                v.push((Tono::Menos, con("−", viejo)));
            }
            v.push((Tono::Mas, con("+", campo(e, "new_string"))));
            v
        }
        "Write" if e["content"].is_string() => vec![(Tono::Mas, con("+", campo(e, "content")))],
        "Bash" => vec![(Tono::Codigo, format!("$ {}", campo(e, "command")))],
        _ if e.is_null() => vec![],
        _ => vec![(Tono::Codigo, serde_json::to_string_pretty(e).unwrap_or_default())],
    }
}

/// `entrada` llega a pedazos: hasta que no se puede leer, la herramienta se ve sin detalle.
pub fn detalle(nombre: &str, entrada: &str, salida: Option<&Salida>, abierta: bool, entera: bool) -> Detalle {
    let e: Value = serde_json::from_str(entrada).unwrap_or_default();
    let texto = resumen(nombre, &e);
    let archivo = ["Read", "Write", "Edit"].contains(&nombre) && !texto.is_empty();
    let resumen = if archivo {
        // Es una ruta seguro, aunque tenga espacios o no parezca una.
        let ruta = Cosa::Ruta {
            ruta: texto.clone(),
            linea: 0,
        };
        Rc::new(Hoja {
            cosas: vec![(0..texto.len(), ruta)],
            texto: texto.into(),
            antes: ENCABEZADO.into(),
            ..Default::default()
        })
    } else {
        Hoja::llana(0, texto, ENCABEZADO)
    };
    let mut d = Detalle {
        resumen,
        partes: vec![],
        recortado: false,
    };
    if !abierta {
        return d;
    }
    let mut todo = pedido(nombre, &e);
    if let Some(s) = salida {
        let vacia = s.texto.trim().is_empty();
        todo.push((Tono::Salida, if vacia { tr!("(sin salida)").into() } else { s.texto.clone() }));
    }
    for (i, (tono, t)) in todo.into_iter().enumerate() {
        let corto = recortar(&t).filter(|_| !entera).map(str::to_string);
        d.recortado |= corto.is_some();
        d.partes.push((tono, Hoja::llana(i as u32 + 1, corto.unwrap_or(t), "\n")));
    }
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_edit_es_un_diff_y_su_archivo_se_puede_abrir() {
        let e = r#"{"file_path":"/a/mi archivo.rs","old_string":"x","new_string":"y\nz"}"#;
        let d = detalle("Edit", e, None, true, false);
        assert_eq!(d.resumen.cosas.len(), 1);
        let v: Vec<_> = d.partes.iter().map(|(t, h)| (*t, h.texto.as_ref())).collect();
        assert_eq!(v, [(Tono::Menos, "− x"), (Tono::Mas, "+ y\n+ z")]);
    }

    #[test]
    fn recorta_lo_largo_salvo_que_se_pida_entero() {
        let larga = Salida {
            texto: "ñ\n".repeat(500),
            error: false,
        };
        let e = r#"{"command":"ls"}"#;
        let corta = detalle("Bash", e, Some(&larga), true, false);
        assert!(corta.recortado && corta.partes[1].1.texto.lines().count() <= RENGLONES + 1);
        let entera = detalle("Bash", e, Some(&larga), true, true);
        assert!(!entera.recortado && entera.partes[1].1.texto.len() == larga.texto.len());
        assert!(recortar("corto").is_none() && recortar(&"ñ".repeat(9000)).is_some());
    }

    #[test]
    fn con_la_entrada_a_medias_no_inventa_nada() {
        let d = detalle("Bash", r#"{"comm"#, None, true, false);
        assert!(d.resumen.texto.is_empty());
    }
}
