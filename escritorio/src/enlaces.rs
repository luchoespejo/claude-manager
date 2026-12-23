//! Qué hay para abrir en un texto: una URL o la ruta de un archivo. Lo usan la terminal y el chat, así los dos reconocen lo mismo.
use alacritty_terminal::{
    grid::Dimensions,
    index::{Column, Line, Point},
    term::{Term, cell::Flags},
};

use crate::terminal::linea_logica;

#[derive(Clone, PartialEq, Debug)]
pub enum Cosa {
    Web(String),
    Ruta { ruta: String, linea: u32 },
}

/// Una cosa y las celdas de la terminal que ocupa.
#[derive(Clone, PartialEq, Debug)]
pub struct Enlace {
    pub cosa: Cosa,
    pub desde: Point,
    pub hasta: Point,
}

/// El renglón entero, aunque esté cortado en varias filas, con la celda de cada letra.
fn renglon<T>(term: &Term<T>, l: Line) -> (Vec<(char, Point)>, Line) {
    let (a, b) = linea_logica(term, l);
    let mut letras = Vec::new();
    for l in a.0..=b.0 {
        for c in 0..term.columns() {
            let p = Point::new(Line(l), Column(c));
            let celda = &term.grid()[p];
            if !celda.flags.intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER) {
                letras.push((celda.c, p));
            }
        }
    }
    (letras, a)
}

pub fn en<T>(term: &Term<T>, donde: Point) -> Option<Enlace> {
    let (letras, _) = renglon(term, donde.line);
    let i = letras.iter().rposition(|(_, p)| *p <= donde)?;

    // El que marcó el programa (OSC 8) manda sobre lo que diga el texto.
    if let Some(h) = term.grid()[letras[i].1].hyperlink() {
        let mismo = |j: usize| term.grid()[letras[j].1].hyperlink().is_some_and(|x| x == h);
        let desde = (0..=i).rev().take_while(|&j| mismo(j)).last()?;
        let hasta = (i..letras.len()).take_while(|&j| mismo(j)).last()?;
        return Some(Enlace {
            cosa: de_uri(h.uri())?,
            desde: letras[desde].1,
            hasta: letras[hasta].1,
        });
    }

    let texto: Vec<char> = letras.iter().map(|x| x.0).collect();
    let (d, h, cosa) = cosa_en(&texto, i)?;
    Some(Enlace {
        cosa,
        desde: letras[d].1,
        hasta: letras[h - 1].1,
    })
}

/// Carpetas nombradas antes de ese punto, de la más cercana a la más lejana. Claude suele escribir «quedó en docs/plan/:» y listar
/// abajo solo los nombres; el servidor prueba primero esas carpetas. Más de 40 renglones arriba ya suele ser otra respuesta.
pub fn pistas<T>(term: &Term<T>, donde: Point) -> Vec<String> {
    let mut salen: Vec<String> = vec![];
    let mut l = donde.line;
    for n in 0..40 {
        let (letras, primera) = renglon(term, l);
        let hasta = if n == 0 {
            letras.iter().take_while(|(_, p)| *p < donde).count()
        } else {
            letras.len()
        };
        let texto: Vec<char> = letras[..hasta].iter().map(|x| x.0).collect();
        carpetas(&texto, &mut salen);
        if salen.len() >= 5 || primera <= term.topmost_line() {
            break;
        }
        l = primera - 1;
    }
    salen.truncate(5);
    salen
}

pub fn carpetas(t: &[char], salen: &mut Vec<String>) {
    let mut i = t.len();
    while i > 0 {
        i -= 1;
        if !de_ruta(t[i]) {
            continue;
        }
        let d = (0..=i).rev().take_while(|&j| de_ruta(t[j])).last().unwrap_or(i);
        let palabra: String = t[d..=i].iter().collect();
        if !palabra.contains("//")
            && let Some((dir, _)) = palabra.rsplit_once('/')
            && !dir.trim_start_matches('/').is_empty()
        {
            let dir = format!("{dir}/");
            if !salen.contains(&dir) {
                salen.push(dir);
            }
        }
        i = d;
    }
}

/// Un hipervínculo marcado por el programa. Una ruta llega como `file://equipo/ruta`, con los caracteres raros en %XX.
pub fn de_uri(u: &str) -> Option<Cosa> {
    if es_web(u) {
        return Some(Cosa::Web(u.into()));
    }
    let resto = u.strip_prefix("file://")?;
    let ruta = resto[resto.find('/')?..].split('#').next()?;
    let (mut bytes, mut i) = (vec![], 0);
    while i < ruta.len() {
        let cod = ruta.as_bytes()[i];
        match ruta.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok()) {
            Some(b) if cod == b'%' => {
                bytes.push(b);
                i += 3;
            }
            _ => {
                bytes.push(cod);
                i += 1;
            }
        }
    }
    // `file:///C:/x`: la barra de adelante es de la dirección, no de la ruta.
    if bytes.len() > 3 && bytes[1].is_ascii_alphabetic() && bytes[2] == b':' && bytes[3] == b'/' {
        bytes.remove(0);
    }
    Some(Cosa::Ruta {
        ruta: String::from_utf8(bytes).ok()?,
        linea: 0,
    })
}

/// La URL o la ruta que cubre la posición `i`, y dónde empieza y termina.
pub fn cosa_en(t: &[char], i: usize) -> Option<(usize, usize, Cosa)> {
    if let Some((d, h)) = url_en(t, i) {
        return Some((d, h, Cosa::Web(t[d..h].iter().collect())));
    }
    ruta_de_windows(t, i).or_else(|| ruta_en(t, i))
}

/// Todo lo que se puede abrir en un texto, con su lugar en bytes.
pub fn todas(texto: &str) -> Vec<(std::ops::Range<usize>, Cosa)> {
    let (letras, mut lugares): (Vec<char>, Vec<usize>) = texto.char_indices().map(|(i, c)| (c, i)).unzip();
    lugares.push(texto.len());
    let (mut v, mut i) = (vec![], 0);
    while i < letras.len() {
        // Solo desde el comienzo de cada palabra: probar letra por letra sería cuadrático en una línea larguísima.
        match cosa_en(&letras, i) {
            // Parado en los dos puntos del final se encuentra otra vez la ruta que ya se marcó.
            Some((d, h, c)) if h > i => {
                v.push((lugares[d]..lugares[h], c));
                i = h;
            }
            _ if de_ruta(letras[i]) => i += letras[i..].iter().take_while(|c| de_ruta(**c)).count(),
            _ => i += 1,
        }
    }
    v
}

/// El destino de un enlace de Markdown. Acá una ruta puede ser cualquier cosa («Makefile»), y la línea va como `#L12` o `:12`.
pub fn de_destino(d: &str) -> Option<Cosa> {
    if d.contains("://") {
        return de_uri(d);
    }
    let letras: Vec<char> = d.chars().collect();
    if let Some((0, h, c)) = letras.first().and_then(|_| ruta_de_windows(&letras, 0))
        && h == letras.len()
    {
        return Some(c);
    }
    let (ruta, linea) = match d.split_once('#') {
        Some((r, l)) => (r, l.trim_start_matches('L').split('-').next().unwrap_or_default()),
        None => d.split_once(':').unwrap_or((d, "")),
    };
    let numero = linea.split(':').next().unwrap_or_default().parse();
    // «mailto:», «javascript:»: lo que sigue a los dos puntos no es una línea.
    if ruta.is_empty() || (d.contains(':') && numero.is_err()) {
        return None;
    }
    Some(Cosa::Ruta {
        ruta: ruta.into(),
        linea: numero.unwrap_or(0),
    })
}

fn de_ruta(c: char) -> bool {
    c.is_alphanumeric() || "_.@+-/~".contains(c)
}

const EXTENSIONES: &str = " md txt go js mjs cjs ts tsx jsx json py cs csproj sln html htm css scss yml yaml toml ini env sh bash zsh sql rs java kt xml svg png jpg jpeg gif webp pdf log lock cfg conf rb php c h cpp hpp vue svelte dart gradle tf proto ";

/// `C:\\Users\\x\\a.rs:12`, con cualquiera de las dos barras. La unidad la distingue de todo lo demás.
fn ruta_de_windows(t: &[char], i: usize) -> Option<(usize, usize, Cosa)> {
    let de_esta = |c: char| de_ruta(c) || c == '\\' || c == ':';
    if !de_esta(t[i]) {
        return None;
    }
    let d = (0..=i).rev().take_while(|&j| de_esta(t[j])).last()?;
    let mut h = (i..t.len()).take_while(|&j| de_esta(t[j])).last()? + 1;
    while h > d && ".:".contains(t[h - 1]) {
        h -= 1;
    }
    if h < d + 4 || !t[d].is_ascii_alphabetic() || t[d + 1] != ':' || !"\\/".contains(t[d + 2]) || t[d + 3] == '/' || i >= h {
        return None;
    }
    let todo: String = t[d..h].iter().collect();
    let mut partes = todo[2..].split(':');
    let ruta = format!("{}{}", &todo[..2], partes.next()?);
    let linea = partes.next().and_then(|n| n.parse().ok()).unwrap_or(0);
    Some((d, h, Cosa::Ruta { ruta, linea }))
}

fn ruta_en(t: &[char], i: usize) -> Option<(usize, usize, Cosa)> {
    let numero = |j: usize| t[j].is_ascii_digit();
    let mut i = i;
    // Parado sobre el «:12:3» del final: la ruta está antes.
    for _ in 0..2 {
        let d = if t[i] == ':' {
            i
        } else if numero(i) {
            let d = (0..=i).rev().take_while(|&j| numero(j)).last()?;
            if d == 0 || t[d - 1] != ':' {
                break;
            }
            d - 1
        } else {
            break;
        };
        i = d.checked_sub(1)?;
    }
    if !de_ruta(t[i]) {
        return None;
    }
    let mut d = (0..=i).rev().take_while(|&j| de_ruta(t[j])).last()?;
    let mut h = (i..t.len()).take_while(|&j| de_ruta(t[j])).last()? + 1;
    // «mirá docs/a.md.»: el punto es de la frase. Y «@docs/a.md» es la forma de claude de nombrar un archivo.
    while h > d && t[h - 1] == '.' {
        h -= 1;
    }
    if t[d] == '@' && t[d..h].iter().filter(|c| **c == '/').count() < 2 {
        d += 1;
    }
    if !(d..h).contains(&i) {
        return None;
    }
    let ruta: String = t[d..h].iter().collect();
    if !parece_ruta(&ruta) {
        return None;
    }
    let mut linea = 0;
    for n in 0..2 {
        let cifras = t[h..].iter().skip(1).take_while(|c| c.is_ascii_digit()).count();
        if t.get(h) != Some(&':') || cifras == 0 {
            break;
        }
        if n == 0 {
            linea = t[h + 1..h + 1 + cifras].iter().collect::<String>().parse().unwrap_or(0);
        }
        h += 1 + cifras;
    }
    Some((d, h, Cosa::Ruta { ruta, linea }))
}

/// Sin carpeta y sin una extensión conocida es más probable que sea texto («v1.2», «e.g.») que una ruta.
fn parece_ruta(r: &str) -> bool {
    if r.contains("//") || r.chars().all(|c| c.is_ascii_digit() || c == '.') {
        return false;
    }
    let ultima = r.trim_end_matches('/').rsplit('/').next().unwrap_or(r);
    let extension = ultima.rsplit_once('.').map(|(_, e)| e.to_lowercase());
    let con_extension = extension
        .as_ref()
        .is_some_and(|e| (1..=10).contains(&e.len()) && e.chars().all(|c| c.is_ascii_alphanumeric()));
    // Con raíz a la vista vale también una carpeta; un solo nivel no, que es como se escriben los comandos («/clear»).
    let con_raiz = ["/", "~/", "./", "../"].iter().any(|p| r.starts_with(p));
    let niveles = r.split('/').filter(|x| !x.is_empty()).count();
    if con_raiz && niveles >= 2 {
        return true;
    }
    con_extension && (r.contains('/') || EXTENSIONES.contains(&format!(" {} ", extension.unwrap_or_default())))
}

fn es_web(u: &str) -> bool {
    u.starts_with("http://") || u.starts_with("https://")
}

/// Rango de la URL que cubre la posición `i`.
fn url_en(t: &[char], i: usize) -> Option<(usize, usize)> {
    let corta = |c: char| c.is_whitespace() || c.is_control() || "<>\"`{}|\\^".contains(c) || ('\u{2500}'..='\u{259f}').contains(&c);
    if corta(t[i]) {
        return None;
    }
    let desde = (0..=i).rev().take_while(|&j| !corta(t[j])).last()?;
    let fin = (i..t.len()).take_while(|&j| !corta(t[j])).last()? + 1;
    // La palabra puede empezar antes que la URL: «(https://…» o «ver:https://…». Vale la última que arranque antes del mouse.
    let empieza = |j: usize| {
        ["http://", "https://"]
            .iter()
            .any(|p| t[j..fin].iter().copied().take(p.len()).eq(p.chars()))
    };
    let d = (desde..fin).filter(|&j| empieza(j)).take_while(|&j| j <= i).last()?;
    let mut h = fin;
    while h > d {
        let c = t[h - 1];
        let suelto = |abre: char, cierra: char| {
            c == cierra && t[d..h].iter().filter(|x| **x == cierra).count() > t[d..h].iter().filter(|x| **x == abre).count()
        };
        // La puntuación del final es de la frase, no de la URL; un paréntesis solo si no se abrió adentro.
        if ".,;:!?'*…".contains(c) || suelto('(', ')') || suelto('[', ']') {
            h -= 1
        } else {
            break;
        }
    }
    (i < h).then_some((d, h))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn busca(t: &str, marca: &str) -> Option<String> {
        let c: Vec<char> = t.chars().collect();
        let i = t[..t.find(marca).unwrap()].chars().count();
        url_en(&c, i).map(|(d, h)| c[d..h].iter().collect())
    }

    fn ruta(t: &str, marca: &str) -> Option<(String, u32)> {
        let c: Vec<char> = t.chars().collect();
        let i = t[..t.find(marca).unwrap()].chars().count();
        match cosa_en(&c, i)?.2 {
            Cosa::Ruta { ruta, linea } => Some((ruta, linea)),
            Cosa::Web(u) => panic!("es una URL: {u}"),
        }
    }

    /// Desde los dos puntos del final se vuelve a encontrar la misma ruta: si no se avanza, la ventana se congela.
    #[test]
    fn una_ruta_seguida_de_dos_puntos_se_marca_una_sola_vez() {
        for (texto, son) in [
            ("src/a.rs:12: falta un punto", 1),
            ("src/a.rs: falta un punto", 1),
            ("src/a.rs:12:3: error en src/b.rs:", 2),
            (r"C:\x\a.rs:12: error", 1),
        ] {
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || tx.send(todas(texto).len()));
            assert_eq!(rx.recv_timeout(std::time::Duration::from_secs(5)), Ok(son), "{texto}");
        }
    }

    #[test]
    fn reconoce_las_rutas_de_windows() {
        let es = |t: &str, m: &str| ruta(t, m).map(|(r, l)| format!("{r} {l}"));
        assert_eq!(
            es(r"mirá C:\Users\x\a.rs:12:3, dale", "x\\").as_deref(),
            Some(r"C:\Users\x\a.rs 12")
        );
        assert_eq!(es(r"en C:\Users\x\a.rs.", "a.rs").as_deref(), Some(r"C:\Users\x\a.rs 0"));
        assert_eq!(es("D:/code/app", "code").as_deref(), Some("D:/code/app 0"));
        assert_eq!(ruta("a:b", "a"), None);
        let de = |d: &str| match de_destino(d) {
            Some(Cosa::Ruta { ruta, linea }) => format!("{ruta} {linea}"),
            x => format!("{x:?}"),
        };
        assert_eq!(de("C:/x/a.rs:7"), "C:/x/a.rs 7");
        assert_eq!(de("file:///C:/x/a%20b.rs"), "C:/x/a b.rs 0");
        assert_eq!(de("src/a.rs:7"), "src/a.rs 7");
    }

    #[test]
    fn encuentra_rutas_y_no_confunde_texto_comun() {
        let va = |r: &str, l| Some((r.to_string(), l));
        assert_eq!(ruta("mirá docs/plan.md.", "plan"), va("docs/plan.md", 0));
        assert_eq!(ruta("en src/main.rs:120:5 falla", "main"), va("src/main.rs", 120));
        assert_eq!(ruta("en src/main.rs:120:5 falla", "20"), va("src/main.rs", 120));
        assert_eq!(ruta("(~/código/año.txt)", "año"), va("~/código/año.txt", 0));
        assert_eq!(ruta("está en /home/x/proy", "proy"), va("/home/x/proy", 0));
        assert_eq!(ruta("leé @docs/a.md", "a.md"), va("docs/a.md", 0));
        assert_eq!(ruta("README.md", "READ"), va("README.md", 0));
        for (t, m) in [
            ("la v1.2 salió", "1.2"),
            ("usá /clear", "clear"),
            ("y/o esto", "o esto"),
            ("son 10:30", "30"),
            ("fin.", "fin"),
        ] {
            assert_eq!(ruta(t, m), None, "{t}");
        }
    }

    #[test]
    fn las_pistas_van_de_la_mas_cercana_a_la_mas_lejana() {
        let mut v = vec![];
        carpetas(&"en docs/viejo/ y src/a.rs, https://a.com/x".chars().collect::<Vec<_>>(), &mut v);
        assert_eq!(v, ["src/", "docs/viejo/"]);
    }

    #[test]
    fn lee_los_hipervinculos_a_archivos() {
        let r = |s: &str| Cosa::Ruta { ruta: s.into(), linea: 0 };
        assert_eq!(de_uri("file://pc/home/a%20b/%C3%B1.md"), Some(r("/home/a b/ñ.md")));
        assert_eq!(de_uri("javascript:alert(1)"), None);
    }

    #[test]
    fn encuentra_la_url_entera_y_deja_afuera_la_puntuacion() {
        assert_eq!(
            busca("mirá https://a.com/x?y=1. Listo", "a.com").as_deref(),
            Some("https://a.com/x?y=1")
        );
        assert_eq!(busca("(ver https://a.com/x)", "a.com").as_deref(), Some("https://a.com/x"));
        assert_eq!(busca("[txt](https://a.com/x_(b))", "a.com").as_deref(), Some("https://a.com/x_(b)"));
        assert_eq!(busca("mirá https://a.com hoy", "hoy"), None);
        assert_eq!(busca("│https://a.com│", "a.com").as_deref(), Some("https://a.com"));
    }
}
