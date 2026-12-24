//! Los temas y las fuentes. Las claves de recursos/temas.json son las que acepta el servidor; los colores son propios de esta ventana.
//!
//! Hay tres fondos, y cada cosa va en el suyo: `barra` (la lista y el panel de la derecha), `panel` (el centro, igual que la terminal)
//! y `flota` (menús, diálogos y todo lo que se abre encima).
use std::{borrow::Cow, collections::HashMap, sync::LazyLock};

use alacritty_terminal::{
    term::color::Colors,
    vte::ansi::{Color, NamedColor, Rgb},
};
use gpui::{App, Font, FontFallbacks, FontFeatures, FontStyle, FontWeight, Global, Hsla, Pixels, SharedString, px, rgb};
use serde::Deserialize;

use crate::api::Ajustes;

#[derive(Deserialize)]
struct Temas {
    ui: HashMap<String, TemaUi>,
    term: HashMap<String, HashMap<String, String>>,
}
#[derive(Deserialize)]
struct TemaUi {
    v: HashMap<String, String>,
    term: HashMap<String, String>,
}

static TEMAS: LazyLock<Temas> =
    LazyLock::new(|| serde_json::from_str(include_str!("../recursos/temas.json")).expect("temas.json viene en el binario"));

/// Los que se ofrecen primero: los más distintos entre sí, medido. Cinco oscuros y tres claros.
pub const PRINCIPALES: [(&str, &str); 8] = [
    ("dark", "Oscuro"),
    ("rosepine", "Rosé Pine"),
    ("gruvbox", "Gruvbox"),
    ("everforest", "Everforest"),
    ("solarized", "Solarized"),
    ("light", "Claro"),
    ("latte", "Latte"),
    ("gruvlight", "Gruvbox claro"),
];
pub const OTROS: [(&str, &str); 9] = [
    ("midnight", "Medianoche"),
    ("graphite", "Grafito"),
    ("nord", "Nord"),
    ("dracula", "Dracula"),
    ("tokyo", "Tokyo Night"),
    ("catppuccin", "Catppuccin"),
    ("onedark", "One Dark"),
    ("ayu", "Ayu Mirage"),
    ("solarizedlight", "Solarized claro"),
];
/// Los colores de terminal que se pueden elegir aparte del tema.
pub const TERMINALES: [(&str, &str); 16] = [
    ("monokai", "Monokai"),
    ("dracula", "Dracula"),
    ("gruvbox", "Gruvbox"),
    ("nord", "Nord"),
    ("tokyo", "Tokyo Night"),
    ("catppuccin", "Catppuccin"),
    ("rosepine", "Rosé Pine"),
    ("onedark", "One Dark"),
    ("everforest", "Everforest"),
    ("ayu", "Ayu Mirage"),
    ("solarized", "Solarized"),
    ("mono", "Mono"),
    ("latte", "Latte"),
    ("gruvlight", "Gruvbox claro"),
    ("solarizedlight", "Solarized claro"),
    ("githublight", "GitHub claro"),
];

pub struct Tema {
    pub barra: Hsla,
    pub panel: Hsla,
    pub flota: Hsla,
    pub linea: Hsla,
    pub linea_flota: Hsla,
    pub texto: Hsla,
    pub apagado: Hsla,
    pub tenue: Hsla,
    pub acento: Hsla,
    pub encima: Hsla,
    pub elegido: Hsla,
    pub bien: Hsla,
    pub aviso: Hsla,
    pub mal: Hsla,
    pub ansi: [Rgb; 16],
    pub term_fondo: Rgb,
    pub term_texto: Rgb,
    pub term_cursor: Rgb,
    pub term_seleccion: Hsla,
    pub fuente: Font,
    pub fuente_ui: SharedString,
    pub tamano: Pixels,
    pub historial: usize,
    pub cursor: String,
    pub parpadea: bool,
    pub zoom: f32, // de la interfaz; 1 es el 100 %
}
impl Global for Tema {}

impl Tema {
    /// El color al pasar el mouse por algo que ya tiene su fondo. `encima` a secas es translúcido: lo reemplazaría y se vería lo de atrás.
    pub fn encima_de(&self, fondo: Hsla) -> Hsla {
        fondo.blend(self.encima)
    }
}

const NOMBRES: [&str; 16] = [
    "black",
    "red",
    "green",
    "yellow",
    "blue",
    "magenta",
    "cyan",
    "white",
    "brightBlack",
    "brightRed",
    "brightGreen",
    "brightYellow",
    "brightBlue",
    "brightMagenta",
    "brightCyan",
    "brightWhite",
];

/// Acepta #rrggbb y #rrggbbaa. El segundo valor es la opacidad.
fn hex(s: &str) -> Option<(Rgb, f32)> {
    let h = s.strip_prefix('#')?;
    let n = u32::from_str_radix(h, 16).ok()?;
    let (n, a) = match h.len() {
        6 => (n, 1.),
        8 => (n >> 8, (n & 0xff) as f32 / 255.),
        _ => return None,
    };
    Some((
        Rgb {
            r: (n >> 16) as u8,
            g: (n >> 8) as u8,
            b: n as u8,
        },
        a,
    ))
}

pub fn hsla(c: Rgb) -> Hsla {
    rgb((c.r as u32) << 16 | (c.g as u32) << 8 | c.b as u32).into()
}

pub fn color(s: &str, si_no: Hsla) -> Hsla {
    hex(s).map(|(c, a)| hsla(c).opacity(a)).unwrap_or(si_no)
}

const MESLO: &str = "MesloLGL Nerd Font Mono";

macro_rules! fuente {
    ($($f:literal),+) => { vec![$(Cow::Borrowed(include_bytes!(concat!("../recursos/fuentes/", $f)).as_slice())),+] };
}

/// Nombre de la familia dentro del archivo (no siempre es el que muestra el menú) y sus archivos.
/// Las fuentes de la terminal, como se eligen.
pub const FUENTES: [(&str, &str); 15] = [
    ("meslo", "Meslo Nerd Font"),
    ("jetbrains", "JetBrains Mono"),
    ("cascadia", "Cascadia Code"),
    ("fira", "Fira Code"),
    ("hack", "Hack"),
    ("sourcecode", "Source Code Pro"),
    ("plex", "IBM Plex Mono"),
    ("geist", "Geist Mono"),
    ("ubuntu", "Ubuntu Mono"),
    ("victor", "Victor Mono"),
    ("roboto", "Roboto Mono"),
    ("inconsolata", "Inconsolata"),
    ("commit", "Commit Mono"),
    ("maple", "Maple Mono"),
    ("iawriter", "iA Writer Mono S"),
];

fn familia(clave: &str) -> (&'static str, Vec<Cow<'static, [u8]>>) {
    match clave {
        "cascadia" => ("Cascadia Code", fuente!("CascadiaCode-Regular.ttf", "CascadiaCode-Bold.ttf")),
        "jetbrains" => ("JetBrains Mono", fuente!("JetBrainsMono-Regular.ttf", "JetBrainsMono-Bold.ttf")),
        "fira" => ("Fira Code", fuente!("FiraCode-Regular.ttf", "FiraCode-Bold.ttf")),
        "hack" => ("Hack", fuente!("Hack-Regular.ttf", "Hack-Bold.ttf")),
        "sourcecode" => ("Source Code Pro", fuente!("SourceCodePro-Regular.ttf", "SourceCodePro-Bold.ttf")),
        "plex" => ("IBM Plex Mono", fuente!("IBMPlexMono-Regular.ttf", "IBMPlexMono-Bold.ttf")),
        "geist" => ("Geist Mono", fuente!("GeistMono-Regular.ttf", "GeistMono-Bold.ttf")),
        "ubuntu" => ("Ubuntu Mono", fuente!("UbuntuMono-Regular.ttf", "UbuntuMono-Bold.ttf")),
        "victor" => ("Victor Mono", fuente!("VictorMono-Regular.ttf", "VictorMono-Bold.ttf")),
        "roboto" => ("Roboto Mono", fuente!("RobotoMono-Regular.ttf", "RobotoMono-Bold.ttf")),
        "inconsolata" => ("Inconsolata", fuente!("Inconsolata-Regular.ttf", "Inconsolata-Bold.ttf")),
        "commit" => ("CommitMono", fuente!("CommitMono-Regular.ttf", "CommitMono-Bold.ttf")),
        "maple" => ("Maple Mono", fuente!("MapleMono-Regular.ttf", "MapleMono-Bold.ttf")),
        "iawriter" => ("iA Writer Mono S", vec![]), // la de Omarchy: se usa la instalada
        _ => (MESLO, vec![]),
    }
}

fn luminancia(c: Rgb) -> f32 {
    let f = |v: u8| {
        let v = v as f32 / 255.;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * f(c.r) + 0.7152 * f(c.g) + 0.0722 * f(c.b)
}

/// De 1 (no se distinguen) a 21, como lo mide WCAG.
fn contraste(a: Rgb, b: Rgb) -> f32 {
    let (a, b) = (luminancia(a), luminancia(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

fn mezclar(a: Rgb, b: Rgb, cuanto: f32) -> Rgb {
    let m = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * cuanto).round() as u8;
    Rgb {
        r: m(a.r, b.r),
        g: m(a.g, b.g),
        b: m(a.b, b.b),
    }
}

/// El mismo color, acercado al del texto lo justo para que se distinga sobre todos esos fondos.
fn asegurar(c: Rgb, texto: Rgb, fondos: &[Rgb], minimo: f32) -> Rgb {
    let pasa = |c: &Rgb| fondos.iter().all(|f| contraste(*c, *f) >= minimo);
    (0..=20).map(|i| mezclar(c, texto, i as f32 / 20.)).find(pasa).unwrap_or(texto)
}

/// Blanco o negro: el que mejor se lee escrito sobre ese color.
pub fn tinta_sobre(c: Hsla) -> Hsla {
    let c = gpui::Rgba::from(c);
    let b = |v: f32| (v * 255.).round() as u8;
    let l = luminancia(Rgb {
        r: b(c.r),
        g: b(c.g),
        b: b(c.b),
    });
    if (l + 0.05) * (l + 0.05) > 1.05 * 0.05 {
        gpui::black()
    } else {
        gpui::white()
    }
}

/// Cuánto tiñe lo elegido. Es translúcido para que sirva igual sobre los tres fondos.
const ELEGIDO: f32 = 0.18;

/// Los colores de un tema de la ventana, ya corregidos para que se lean.
struct Colores {
    barra: Rgb,
    panel: Rgb,
    flota: Rgb,
    linea: Rgb,
    linea_flota: Rgb,
    texto: Rgb,
    apagado: Rgb,
    tenue: Rgb,
    acento: Rgb,
    bien: Rgb,
    aviso: Rgb,
    mal: Rgb,
}

fn ui(clave: &str) -> &'static TemaUi {
    TEMAS.ui.get(clave).unwrap_or(&TEMAS.ui["dark"])
}

fn colores(clave: &str, acento: &str) -> Colores {
    let u = ui(clave);
    let v = |k: &str| {
        u.v.get(k)
            .and_then(|s| hex(s))
            .unwrap_or_else(|| panic!("al tema {clave} le falta {k}"))
            .0
    };
    let (barra, panel, flota, texto) = (v("bg"), v("panel"), v("menu-bg"), v("fg"));
    let fondos = [barra, panel, flota];
    let acento = asegurar(hex(acento).map_or_else(|| v("accent"), |c| c.0), texto, &fondos, 3.);
    let con_elegido: Vec<Rgb> = fondos.iter().flat_map(|f| [*f, mezclar(*f, acento, ELEGIDO)]).collect();
    let icono = |k: &str| asegurar(v(k), texto, &fondos, 3.);
    Colores {
        barra,
        panel,
        flota,
        linea: v("line"),
        linea_flota: v("menu-line"),
        texto,
        apagado: asegurar(v("mute"), texto, &con_elegido, 4.5),
        tenue: asegurar(v("dim"), texto, &fondos, 2.5),
        acento,
        bien: icono("ok"),
        aviso: icono("warn"),
        mal: icono("bad"),
    }
}

/// Lo que hace falta para dibujar un tema en chico sin aplicarlo.
pub struct Muestra {
    pub barra: Hsla,
    pub panel: Hsla,
    pub linea: Hsla,
    pub texto: Hsla,
    pub apagado: Hsla,
    pub acento: Hsla,
    pub estados: [Hsla; 3],
}

pub fn muestra(clave: &str) -> Muestra {
    let c = colores(clave, "");
    Muestra {
        barra: hsla(c.barra),
        panel: hsla(c.panel),
        linea: hsla(c.linea),
        texto: hsla(c.texto),
        apagado: hsla(c.apagado),
        acento: hsla(c.acento),
        estados: [hsla(c.bien), hsla(c.aviso), hsla(c.mal)],
    }
}

/// Al arrancar: carga las fuentes y pone el tema.
pub fn aplicar(a: &Ajustes, cx: &mut App) {
    let archivos = vec![
        Cow::Borrowed(include_bytes!("../../internal/web/static/fonts/MesloLGLNerdFontMono-Regular.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../../internal/web/static/fonts/MesloLGLNerdFontMono-Bold.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../recursos/fuentes/Figtree-Regular.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../recursos/fuentes/Figtree-SemiBold.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../recursos/fuentes/Figtree-Italic.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../recursos/fuentes/Figtree-SemiBoldItalic.ttf").as_slice()),
    ];
    if let Err(e) = cx.text_system().add_fonts(archivos) {
        eprintln!("no pude cargar las fuentes: {e:#}");
    }
    let fuente = fuente(&a.font_family, cx);
    cx.set_global(armar(a, fuente));
}

/// La de la terminal. Si no viene con la app ni está instalada, Meslo.
fn fuente(clave: &str, cx: &App) -> Font {
    let (nombre, archivos) = familia(clave);
    let esta = || cx.text_system().all_font_names().iter().any(|n| n == nombre);
    if !esta()
        && let Err(e) = cx.text_system().add_fonts(archivos)
    {
        eprintln!("no pude cargar {nombre}: {e:#}");
    }
    let nombre = if esta() { nombre } else { MESLO };
    Font {
        family: nombre.into(),
        features: FontFeatures::disable_ligatures(),
        fallbacks: Some(FontFallbacks::from_fonts(vec![MESLO.into()])),
        weight: FontWeight::NORMAL,
        style: FontStyle::Normal,
    }
}

/// Cambia cómo se ve, y en qué idioma, con la ventana abierta.
pub fn cambiar(a: &Ajustes, cx: &mut App) {
    crate::idioma::poner(&a.lang);
    let fuente = fuente(&a.font_family, cx);
    cx.set_global(armar(a, fuente));
    cx.refresh_windows();
}

fn armar(a: &Ajustes, fuente: Font) -> Tema {
    let c = colores(&a.theme, &a.accent);
    let term = TEMAS.term.get(&a.term_theme).unwrap_or(&ui(&a.theme).term);
    let t = |k: &str, si_no: Rgb| term.get(k).and_then(|s| hex(s)).map(|c| c.0).unwrap_or(si_no);
    let term_texto = t("foreground", c.texto);
    let term_fondo = t("background", c.panel);
    // El negro y el blanco quedan como son: se usan de fondo. El gris (8) es el de los comentarios y Solarized lo trae del color del fondo.
    let ansi = std::array::from_fn(|i| {
        let x = t(NOMBRES[i], term_texto);
        match i {
            0 | 7 | 15 => x,
            8 => asegurar(x, term_texto, &[term_fondo], 2.5),
            _ => asegurar(x, term_texto, &[term_fondo], 3.),
        }
    });
    let (texto, acento) = (hsla(c.texto), hsla(c.acento));
    Tema {
        barra: hsla(c.barra),
        panel: hsla(c.panel),
        flota: hsla(c.flota),
        linea: hsla(c.linea),
        linea_flota: hsla(c.linea_flota),
        texto,
        apagado: hsla(c.apagado),
        tenue: hsla(c.tenue),
        acento,
        encima: texto.opacity(0.08),
        elegido: acento.opacity(ELEGIDO),
        bien: hsla(c.bien),
        aviso: hsla(c.aviso),
        mal: hsla(c.mal),
        ansi,
        term_fondo,
        term_texto,
        term_cursor: t("cursor", term_texto),
        term_seleccion: color(term.get("selectionBackground").map_or("", String::as_str), acento.opacity(0.3)),
        fuente,
        fuente_ui: "Figtree".into(),
        tamano: px(a.font_size.clamp(8., 32.)),
        historial: a.scrollback.clamp(500, 100_000),
        cursor: a.cursor_style.clone(),
        parpadea: a.cursor_blink,
        zoom: a.zoom(),
    }
}

impl Tema {
    /// Color por índice de la paleta de 256 más los especiales (texto, fondo, cursor), respetando lo que el programa redefinió.
    pub fn indice(&self, i: usize, propios: &Colors) -> Rgb {
        if let Some(c) = propios[i] {
            return c;
        }
        match i {
            0..16 => self.ansi[i],
            16..232 => {
                let n = i - 16;
                let paso = |v: usize| if v == 0 { 0 } else { (55 + v * 40) as u8 };
                Rgb {
                    r: paso(n / 36),
                    g: paso(n / 6 % 6),
                    b: paso(n % 6),
                }
            }
            232..256 => {
                let v = (8 + (i - 232) * 10) as u8;
                Rgb { r: v, g: v, b: v }
            }
            i if i == NamedColor::Background as usize => self.term_fondo,
            i if i == NamedColor::Cursor as usize => self.term_cursor,
            i if (NamedColor::DimBlack as usize..=NamedColor::DimWhite as usize).contains(&i) => {
                self.ansi[i - NamedColor::DimBlack as usize]
            }
            _ => self.term_texto,
        }
    }

    /// `negrita`: los 8 colores básicos en negrita van en su versión brillante, como en xterm.js.
    pub fn resolver(&self, c: Color, negrita: bool, propios: &Colors) -> Rgb {
        match c {
            Color::Spec(c) => c,
            Color::Indexed(i) if negrita && i < 8 => self.indice(i as usize + 8, propios),
            Color::Indexed(i) => self.indice(i as usize, propios),
            Color::Named(n) if negrita && (n as usize) < 8 => self.indice(n as usize + 8, propios),
            Color::Named(n) => self.indice(n as usize, propios),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn todos() -> impl Iterator<Item = &'static str> {
        PRINCIPALES.iter().chain(&OTROS).map(|x| x.0)
    }

    /// Distancia entre dos colores como los ve una persona (CIE76): por debajo de 5 cuesta decir que son distintos.
    fn distancia(a: Rgb, b: Rgb) -> f32 {
        let lab = |c: Rgb| {
            let f = |v: u8| {
                let v = v as f32 / 255.;
                if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
            };
            let (r, g, b) = (f(c.r), f(c.g), f(c.b));
            let h = |t: f32| if t > 0.008856 { t.cbrt() } else { 7.787 * t + 16. / 116. };
            let x = h((0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.95047);
            let y = h(0.2126 * r + 0.7152 * g + 0.0722 * b);
            let z = h((0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.08883);
            [116. * y - 16., 500. * (x - y), 200. * (y - z)]
        };
        let (a, b) = (lab(a), lab(b));
        (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt()
    }

    #[test]
    fn estan_todos_y_completos() {
        assert_eq!(todos().count(), TEMAS.ui.len());
        for k in todos() {
            assert!(TEMAS.ui.contains_key(k), "{k}");
            assert!(
                NOMBRES.iter().all(|n| TEMAS.ui[k].term.contains_key(*n)),
                "{k}: faltan colores de terminal"
            );
        }
        assert_eq!(TERMINALES.len(), TEMAS.term.len());
        assert!(TERMINALES.iter().all(|x| TEMAS.term.contains_key(x.0)));
    }

    #[test]
    fn se_leen() {
        for k in todos() {
            // Con el acento del tema y con uno elegido aparte, que puede no combinar.
            for acento in ["", "#7aa2f7", "#ffcc66", "#222222"] {
                let c = colores(k, acento);
                for f in [c.barra, c.panel, c.flota] {
                    let marcado = mezclar(f, c.acento, ELEGIDO);
                    for (que, x, fondo, minimo) in [
                        ("texto", c.texto, f, 5.5),
                        ("texto elegido", c.texto, marcado, 4.5),
                        ("apagado", c.apagado, f, 4.5),
                        ("apagado elegido", c.apagado, marcado, 4.5),
                        ("acento", c.acento, f, 3.),
                        ("bien", c.bien, f, 3.),
                        ("aviso", c.aviso, f, 3.),
                        ("mal", c.mal, f, 3.),
                    ] {
                        let r = contraste(x, fondo);
                        assert!(r >= minimo, "{k} con «{acento}»: {que} da {r:.2}");
                    }
                }
            }
        }
    }

    #[test]
    fn pasar_el_mouse_no_vuelve_translucido() {
        for k in todos() {
            let t = armar(
                &Ajustes {
                    theme: k.into(),
                    ..Default::default()
                },
                gpui::font("x"),
            );
            for f in [t.barra, t.panel, t.flota] {
                let encima = t.encima_de(f);
                assert_eq!(encima.a, 1., "{k}");
                assert_ne!(encima, f, "{k}: no se nota que el mouse está encima");
            }
        }
    }

    #[test]
    fn la_terminal_se_lee() {
        let fuente = gpui::font("x");
        let propias = todos().map(|k| (k, ""));
        for (theme, term) in propias.chain(TERMINALES.iter().map(|x| ("dark", x.0))) {
            let a = Ajustes {
                theme: theme.into(),
                term_theme: term.into(),
                ..Default::default()
            };
            let t = armar(&a, fuente.clone());
            let r = contraste(t.term_texto, t.term_fondo);
            // Solarized claro, elegido aparte, va con su paleta publicada: da 4,1.
            assert!(r >= if term.is_empty() { 4.5 } else { 4. }, "{theme}/{term}: el texto da {r:.2}");
            for i in (1..7).chain(9..15) {
                assert!(contraste(t.ansi[i], t.term_fondo) >= 3., "{theme}/{term}: {}", NOMBRES[i]);
            }
        }
    }

    #[test]
    fn los_estados_no_se_confunden() {
        for k in todos() {
            let c = colores(k, "");
            for (a, b) in [
                (c.bien, c.aviso),
                (c.aviso, c.mal),
                (c.bien, c.mal),
                (c.acento, c.aviso),
                (c.acento, c.mal),
                (c.acento, c.bien),
            ] {
                assert!(distancia(a, b) >= 15., "{k}: {a:?} y {b:?} dan {:.1}", distancia(a, b));
            }
        }
    }

    #[test]
    fn los_principales_son_distintos() {
        for (i, a) in PRINCIPALES.iter().enumerate() {
            for b in &PRINCIPALES[i + 1..] {
                let (x, y) = (colores(a.0, ""), colores(b.0, ""));
                let fondos = [(x.barra, y.barra), (x.panel, y.panel), (x.flota, y.flota)];
                let d = fondos.iter().map(|(p, q)| distancia(*p, *q)).sum::<f32>() / 3.;
                assert!(d >= 7., "{} y {}: {d:.1}", a.1, b.1);
            }
        }
    }

    #[test]
    fn la_tinta_se_elige_por_contraste() {
        assert_eq!(tinta_sobre(rgb(0x8839ef).into()), gpui::white()); // el violeta de Latte
        assert_eq!(tinta_sobre(rgb(0xfabd2f).into()), gpui::black());
    }
}
