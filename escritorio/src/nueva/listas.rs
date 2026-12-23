//! Qué carpetas se ofrecen y en qué orden. Sin nada de pantalla, para poder probarlo.
use crate::ventana::corta;

const MAXIMO: usize = 40;

/// Una carpeta con sesiones: de acá se deduce a dónde va una nueva.
#[derive(Clone, Debug, PartialEq)]
pub struct Conocida {
    pub ruta: String,
    pub workspace: String,
    pub cuenta: String,
}

pub fn conocidas<'a>(sesiones: impl Iterator<Item = &'a crate::api::Sesion>) -> Vec<Conocida> {
    let mut v: Vec<Conocida> = vec![];
    for s in sesiones {
        let c = Conocida {
            ruta: corta(&s.cwd),
            workspace: s.workspace.clone(),
            cuenta: s.profile.clone(),
        };
        if !v.contains(&c) {
            v.push(c);
        }
    }
    v
}

pub fn partir(texto: &str) -> Option<(&str, &str)> {
    let i = texto.rfind('/')?;
    Some((&texto[..=i], &texto[i + 1..]))
}

/// La ruta de una carpeta adentro de otra; la raíz ya termina en barra.
pub fn unir(madre: &str, hija: &str) -> String {
    format!("{}/{hija}", madre.trim_end_matches('/'))
}

pub fn hijas_de(lugar: &str, filtro: &str, hijas: &[String]) -> Vec<String> {
    let f = filtro.to_lowercase();
    hijas
        .iter()
        .filter(|d| d.to_lowercase().contains(&f))
        .map(|d| unir(lugar, d))
        .collect()
}

/// Busca por palabras sueltas. Primero lo que coincide en el nombre; a igualdad, las carpetas en uso.
pub fn buscar(texto: &str, conocidas: &[Conocida], otras: &[String]) -> Vec<String> {
    let palabras: Vec<String> = texto.to_lowercase().split_whitespace().map(String::from).collect();
    let mut rutas: Vec<&String> = vec![];
    for r in conocidas.iter().map(|c| &c.ruta) {
        if !rutas.contains(&r) {
            rutas.push(r);
        }
    }
    if palabras.is_empty() {
        return rutas.into_iter().take(MAXIMO).cloned().collect();
    }
    rutas.extend(otras);
    let mut con_nota: Vec<(u8, &String)> = rutas
        .into_iter()
        .filter_map(|r| {
            let minus = r.to_lowercase();
            let nombre = partir(&minus).map_or(minus.as_str(), |(_, n)| n);
            let nota = if nombre.starts_with(&palabras[0]) && palabras.iter().all(|p| nombre.contains(p)) {
                0
            } else if palabras.iter().all(|p| nombre.contains(p)) {
                1
            } else if palabras.iter().all(|p| minus.contains(p)) {
                2
            } else {
                return None;
            };
            Some((nota, r))
        })
        .collect();
    con_nota.sort_by_key(|(nota, _)| *nota); // estable: conserva el orden de uso
    con_nota.into_iter().take(MAXIMO).map(|(_, r)| r.clone()).collect()
}

/// La carpeta conocida que comparte más tramos de la ruta; a igualdad, la primera.
pub fn mas_cercana<'a>(ruta: &str, conocidas: &'a [Conocida]) -> Option<&'a Conocida> {
    let comunes = |c: &Conocida| ruta.split('/').zip(c.ruta.split('/')).take_while(|(a, b)| a == b).count();
    let mut mejor: Option<(usize, &Conocida)> = None;
    for c in conocidas {
        let exacta = usize::from(c.ruta == ruta); // una subcarpeta comparte los mismos tramos que la carpeta misma
        let n = comunes(c) * 2 + exacta;
        if mejor.is_none_or(|(m, _)| n > m) {
            mejor = Some((n, c));
        }
    }
    mejor.map(|(_, c)| c)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn con(ruta: &str, cuenta: &str) -> Conocida {
        Conocida {
            ruta: ruta.into(),
            workspace: String::new(),
            cuenta: cuenta.into(),
        }
    }

    #[test]
    fn la_cuenta_sale_de_la_carpeta_mas_cercana() {
        let c = [
            con("~/code/personal/uno", "P"),
            con("~/code/empresa/dos", "W"),
            con("~/code/empresa/dos/sub", "X"),
        ];
        let de = |r| mas_cercana(r, &c).unwrap().cuenta.as_str();
        assert_eq!(de("~/code/empresa/nuevo"), "W");
        assert_eq!(de("~/code/personal/github/otro"), "P");
        assert_eq!(de("~/code/empresa/dos"), "W");
        assert_eq!(de("~/code/empresa/dos/sub"), "X");
    }

    #[test]
    fn busca_por_nombre_y_encuentra_proyectos_sin_sesion() {
        let c = [con("~/a/visor", ""), con("~/web/api", "")];
        let otras = ["~/a/web".to_string()];
        assert_eq!(buscar("", &c, &otras), ["~/a/visor", "~/web/api"]);
        // El que se llama así va antes que el que solo lo tiene en la ruta.
        assert_eq!(buscar("web", &c, &otras), ["~/a/web", "~/web/api"]);
        assert!(buscar("nada", &c, &otras).is_empty());
    }

    #[test]
    fn filtra_lo_que_hay_en_una_carpeta() {
        let d = ["uno".to_string(), "Dos".to_string()];
        assert_eq!(hijas_de("~/x", "d", &d), ["~/x/Dos"]);
        assert_eq!(hijas_de("/", "", &d), ["/uno", "/Dos"]);
    }
}
