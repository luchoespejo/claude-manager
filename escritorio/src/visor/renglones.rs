//! Un archivo o un diff partido en renglones, listo para mostrar de a pedazos.
use gpui::SharedString;

use crate::escrito::markdown::{Hoja, Nodo, leer};

const ANCHO: usize = 4000; // letras de un renglón: uno de un archivo minificado puede tener todo el archivo

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tono {
    Normal,
    Mas,
    Menos,
    Tramo,    // @@ … @@
    Cabecera, // de qué archivo o commit se trata
}

pub struct Renglon {
    pub tono: Tono,
    pub texto: SharedString,
}

pub enum Contenido {
    Renglones { filas: Vec<Renglon>, numerados: bool },
    Markdown(Vec<Nodo>),
    Mezcla { nodos: Vec<Nodo>, filas: Vec<Renglon> },
}

fn partir(texto: &str) -> impl Iterator<Item = String> + '_ {
    texto.lines().map(|l| match l.char_indices().nth(ANCHO) {
        Some((i, _)) => format!("{}…", &l[..i]),
        None => l.to_string(),
    })
}

pub fn texto(t: &str) -> Contenido {
    let filas = partir(t).map(|l| Renglon {
        tono: Tono::Normal,
        texto: l.into(),
    });
    Contenido::Renglones {
        filas: filas.collect(),
        numerados: true,
    }
}

/// Texto para leer, sin formato: un «#» o un «*» son lo que alguien escribió, no un título ni una cursiva.
pub fn parrafos(t: &str) -> Contenido {
    let mut v: Vec<String> = vec![];
    let mut seguido = false; // el renglón anterior era del mismo párrafo
    for l in partir(t) {
        if l.trim().is_empty() {
            seguido = false;
            continue;
        }
        match v.last_mut().filter(|_| seguido) {
            Some(p) => {
                p.push('\n');
                p.push_str(&l);
            }
            None => v.push(l),
        }
        seguido = true;
    }
    let nodo = |(i, p): (usize, String)| Nodo::Parrafo(Hoja::llana(1, p, if i == 0 { "" } else { "\n\n" }));
    Contenido::Markdown(v.into_iter().enumerate().map(nodo).collect())
}

/// Un diff de git, o un commit entero con su mensaje. Se sigue la cuenta de cada tramo: un renglón borrado que decía «-- algo» se ve
/// como «--- algo» y no es una cabecera.
pub fn diff(t: &str) -> Contenido {
    let (mut quedan_viejas, mut quedan_nuevas) = (0usize, 0usize);
    let filas = partir(t).map(|l| {
        let tono = if quedan_viejas + quedan_nuevas > 0 {
            match l.as_bytes().first() {
                Some(b'+') => {
                    quedan_nuevas = quedan_nuevas.saturating_sub(1);
                    Tono::Mas
                }
                Some(b'-') => {
                    quedan_viejas = quedan_viejas.saturating_sub(1);
                    Tono::Menos
                }
                Some(b'\\') => Tono::Cabecera, // «\ No newline at end of file»
                _ => {
                    (quedan_viejas, quedan_nuevas) = (quedan_viejas.saturating_sub(1), quedan_nuevas.saturating_sub(1));
                    Tono::Normal
                }
            }
        } else if let Some((v, n)) = tramo(&l) {
            (quedan_viejas, quedan_nuevas) = (v, n);
            Tono::Tramo
        } else {
            Tono::Cabecera
        };
        Renglon { tono, texto: l.into() }
    });
    Contenido::Renglones {
        filas: filas.collect(),
        numerados: false,
    }
}

/// Un texto y abajo un diff, en una sola lista: se leen de corrido.
pub fn mezcla(cuerpo: &str, cambios: &str) -> Contenido {
    let filas = match diff(cambios) {
        Contenido::Renglones { filas, .. } => filas,
        _ => vec![],
    };
    Contenido::Mezcla {
        nodos: leer(cuerpo),
        filas,
    }
}

/// «@@ -10,3 +10,5 @@»: cuántos renglones tiene de cada lado.
fn tramo(l: &str) -> Option<(usize, usize)> {
    // El diff de un merge usa más arrobas y más columnas: no se sigue, y sus renglones quedan sin color.
    let (rangos, _) = l.strip_prefix("@@ -")?.split_once(" @@")?;
    let (v, n) = rangos.split_once(" +")?;
    let largo = |r: &str| r.split_once(',').map_or(Some(1), |(_, n)| n.parse().ok());
    Some((largo(v)?, largo(n)?))
}

pub fn markdown(t: &str) -> Contenido {
    Contenido::Markdown(leer(t))
}

/// Qué es un archivo según su extensión: decide cómo se muestra y qué ofrece su menú.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tipo {
    Texto,
    Markdown,
    Imagen,
    Afuera, // video, PDF y las imágenes que no se saben dibujar: los abre su programa
}

pub fn tipo(ruta: &str) -> Tipo {
    let ext = ruta.rsplit('/').next().and_then(|n| n.rsplit_once('.')).map(|x| x.1.to_lowercase());
    match ext.as_deref().unwrap_or_default() {
        "md" | "markdown" | "mdx" => Tipo::Markdown,
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg" | "ico" => Tipo::Imagen,
        "avif" | "mp4" | "m4v" | "webm" | "ogv" | "mov" | "pdf" => Tipo::Afuera,
        _ => Tipo::Texto,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_texto_sin_formato_queda_como_se_escribio() {
        let Contenido::Markdown(v) = parrafos("# no es título\nusar <input> y *.ts y *.js\n---\n\n\notro en src/a.ts:4") else {
            panic!()
        };
        let mut h = vec![];
        v.iter().for_each(|n| n.hojas(&mut h));
        let textos: Vec<&str> = h.iter().map(|h| h.texto.as_ref()).collect();
        assert_eq!(textos, ["# no es título\nusar <input> y *.ts y *.js\n---", "otro en src/a.ts:4"]);
        assert_eq!(h[1].cosas.len(), 1, "las rutas se reconocen igual");
    }

    fn tonos(t: &str) -> Vec<Tono> {
        match diff(t) {
            Contenido::Renglones { filas, .. } => filas.iter().map(|f| f.tono).collect(),
            _ => vec![],
        }
    }

    #[test]
    fn el_diff_sigue_la_cuenta_de_cada_tramo() {
        use Tono::*;
        let t = "diff --git a/x b/x\n--- a/x\n+++ b/x\n@@ -1,3 +1,2 @@ fn\n igual\n--- era un comentario\n-otra\n+nueva\n\\ No newline at end of file\ndiff --git a/y b/y";
        assert_eq!(
            tonos(t),
            [Cabecera, Cabecera, Cabecera, Tramo, Normal, Menos, Menos, Mas, Cabecera, Cabecera]
        );
        assert_eq!(tonos("@@ -0,0 +1 @@\n+++ suma"), [Tramo, Mas]);
    }

    #[test]
    fn un_renglon_gigante_se_corta_sin_partir_letras() {
        let Contenido::Renglones { filas, .. } = texto(&"ñ".repeat(ANCHO + 5)) else {
            panic!()
        };
        assert_eq!(filas[0].texto.chars().count(), ANCHO + 1);
    }

    #[test]
    fn el_tipo_sale_de_la_extension() {
        assert_eq!(tipo("/a.b/LEEME.MD"), Tipo::Markdown);
        assert_eq!(tipo("/a.png/Makefile"), Tipo::Texto);
        assert_eq!(tipo("x.PDF"), Tipo::Afuera);
    }
}
