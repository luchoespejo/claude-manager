//! Lo que se muestra de un repo, sin dibujarlo: en qué grupo va cada cambio, el árbol de carpetas y los carriles del grafo.
use std::collections::{BTreeMap, HashMap, HashSet};

use serde::Deserialize;

#[derive(Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Repo {
    pub repo: bool,
    pub error: String,
    pub root: String,
    pub name: String,
    pub branch: String,
    pub detached: bool,
    pub upstream: String,
    pub ahead: u32,
    pub behind: u32,
    pub files: Vec<Archivo>,
}

#[derive(Clone, Default, PartialEq, Debug, Deserialize)]
#[serde(default)]
pub struct Archivo {
    pub path: String,
    pub x: String, // cómo está en stage
    pub y: String, // cómo está en la carpeta
    pub orig: String,
    pub kind: String,
}

#[derive(Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Commit {
    pub hash: String,
    pub parents: Vec<String>,
    pub author: String,
    pub at: i64,
    pub refs: String,
    pub subject: String,
}

#[derive(Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Grafo {
    pub commits: Vec<Commit>,
    pub head: String,
}

#[derive(Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Pendientes {
    pub upstream: bool,
    pub incoming: Vec<Suelto>,
    pub outgoing: Vec<Suelto>,
}

/// Un commit de los que faltan bajar o subir.
#[derive(Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Suelto {
    pub hash: String,
    pub subject: String,
    pub author: String,
    pub at: String,
}

#[derive(Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Detalle {
    pub message: String,
    pub author: String,
    pub date: String,
    pub files: Vec<Tocado>,
}

#[derive(Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Tocado {
    pub status: String,
    pub path: String,
    pub orig: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Grupo {
    Conflictos,
    Stage,
    Cambios,
    Nuevos,
}

impl Grupo {
    pub const TODOS: [Self; 4] = [Self::Conflictos, Self::Stage, Self::Cambios, Self::Nuevos];

    pub fn titulo(self) -> &'static str {
        match self {
            Self::Conflictos => tr!("Conflictos"),
            Self::Stage => tr!("En stage"),
            Self::Cambios => tr!("Cambios"),
            Self::Nuevos => tr!("Sin seguimiento"),
        }
    }

    /// Un archivo puede estar en dos: lo que ya se agregó y lo que se siguió tocando.
    pub fn tiene(self, a: &Archivo) -> bool {
        let seguido = a.kind != "conflict" && a.kind != "untracked";
        match self {
            Self::Conflictos => a.kind == "conflict",
            Self::Stage => seguido && a.x != ".",
            Self::Cambios => seguido && a.y != ".",
            Self::Nuevos => a.kind == "untracked",
        }
    }

    /// Cómo se le pide su diff al servidor.
    pub fn modo(self) -> &'static str {
        match self {
            Self::Stage => "staged",
            Self::Nuevos => "untracked",
            _ => "",
        }
    }

    pub fn letra(self, a: &Archivo) -> &str {
        match self {
            Self::Conflictos => "C",
            Self::Nuevos => "U",
            Self::Stage => &a.x,
            Self::Cambios => &a.y,
        }
    }
}

pub fn que_paso(letra: &str) -> &'static str {
    match letra {
        "M" => tr!("Modificado"),
        "A" => tr!("Agregado"),
        "D" => tr!("Eliminado"),
        "R" => tr!("Renombrado"),
        "C" => tr!("Conflicto de merge"),
        "U" => tr!("Sin seguimiento"),
        "T" => tr!("Cambió el tipo"),
        _ => tr!("Cambiado"),
    }
}

/// Las rutas que hay que nombrarle a git. Un renombrado son dos: sacar de stage solo la nueva dejaría ahí el borrado de la vieja.
pub fn rutas(a: &Archivo, g: Grupo) -> Vec<String> {
    let vieja = (g == Grupo::Stage && !a.orig.is_empty()).then(|| a.orig.clone());
    std::iter::once(a.path.clone()).chain(vieja).collect()
}

/// Una línea del árbol de cambios.
#[derive(Clone, PartialEq, Debug)]
pub enum Rama {
    Carpeta {
        nivel: usize,
        nombre: String,
        ruta: String,
        cerrada: bool,
    },
    Archivo {
        nivel: usize,
        nombre: String,
        cual: usize,
    }, // su lugar en la lista que se pasó
}

#[derive(Default)]
struct Nudo {
    carpetas: BTreeMap<String, Nudo>,
    archivos: Vec<(String, usize)>,
}

/// Una carpeta con un solo hijo carpeta se junta con él (src/app/core), como en VS Code.
pub fn arbol<'a>(rutas: impl Iterator<Item = (usize, &'a str)>, cerradas: &HashSet<String>) -> Vec<Rama> {
    let mut raiz = Nudo::default();
    for (i, r) in rutas {
        let mut n = &mut raiz;
        // Una carpeta sin seguimiento que es otro repo viene con la barra al final.
        let (carpeta, nombre) = r.trim_end_matches('/').rsplit_once('/').unwrap_or(("", r));
        for p in carpeta.split('/').filter(|p| !p.is_empty()) {
            n = n.carpetas.entry(p.to_string()).or_default();
        }
        n.archivos.push((nombre.to_string(), i));
    }
    let mut v = vec![];
    recorrer(raiz, 0, "", cerradas, &mut v);
    v
}

fn recorrer(n: Nudo, nivel: usize, antes: &str, cerradas: &HashSet<String>, v: &mut Vec<Rama>) {
    for (mut nombre, mut hijo) in n.carpetas {
        while hijo.archivos.is_empty() && hijo.carpetas.len() == 1 {
            let Some((k, h)) = hijo.carpetas.pop_first() else { break };
            nombre = format!("{nombre}/{k}");
            hijo = h;
        }
        let ruta = format!("{antes}{nombre}");
        let cerrada = cerradas.contains(&ruta);
        let adentro = format!("{ruta}/");
        v.push(Rama::Carpeta {
            nivel,
            nombre,
            ruta,
            cerrada,
        });
        if !cerrada {
            recorrer(hijo, nivel + 1, &adentro, cerradas, v);
        }
    }
    let mut archivos = n.archivos;
    archivos.sort();
    v.extend(archivos.into_iter().map(|(nombre, cual)| Rama::Archivo { nivel, nombre, cual }));
}

/// Por dónde pasan las líneas del grafo en la altura de un commit.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Carriles {
    pub propio: usize,
    pub viene: bool,        // hay un hijo arriba
    pub sigue: bool,        // hay un padre abajo
    pub pasan: Vec<usize>,  // de otros, de arriba a abajo
    pub llegan: Vec<usize>, // otros hijos que terminan acá
    pub salen: Vec<usize>,  // hacia los otros padres de un merge
}

/// Cada carril «espera» un commit. Un commit ocupa el que lo esperaba, o uno libre, y deja en su lugar a su primer padre; los otros
/// padres abren un carril o usan el que ya los esperaba.
pub fn carriles(commits: &[Commit]) -> Vec<Carriles> {
    let mut espera: Vec<Option<&str>> = vec![];
    let libre = |e: &[Option<&str>]| e.iter().position(Option::is_none).unwrap_or(e.len());
    let poner = |e: &mut Vec<Option<&str>>, i: usize| {
        if i == e.len() {
            e.push(None)
        }
    };
    let mut salida = Vec::with_capacity(commits.len());
    for c in commits {
        let esperado = espera.iter().position(|e| *e == Some(c.hash.as_str()));
        let propio = esperado.unwrap_or_else(|| libre(&espera));
        poner(&mut espera, propio);
        let mut f = Carriles {
            propio,
            viene: esperado.is_some(),
            sigue: !c.parents.is_empty(),
            ..Default::default()
        };
        for (i, e) in espera.iter_mut().enumerate().filter(|(i, _)| *i != propio) {
            if *e == Some(c.hash.as_str()) {
                f.llegan.push(i);
                *e = None;
            } else if e.is_some() {
                f.pasan.push(i);
            }
        }
        espera[propio] = c.parents.first().map(String::as_str);
        for p in c.parents.iter().skip(1) {
            let i = espera.iter().position(|e| *e == Some(p.as_str())).unwrap_or_else(|| libre(&espera));
            poner(&mut espera, i);
            espera[i] = Some(p.as_str());
            f.salen.push(i);
        }
        while espera.last() == Some(&None) {
            espera.pop();
        }
        salida.push(f);
    }
    salida
}

/// Cuántos carriles hay que dibujar en ese tramo.
pub fn ancho(c: &[Carriles]) -> usize {
    let mas = |c: &Carriles| {
        let otros = c.pasan.iter().chain(&c.llegan).chain(&c.salen).copied().max().unwrap_or(0);
        otros.max(c.propio) + 1
    };
    c.iter().map(mas).max().unwrap_or(1)
}

#[derive(Clone, PartialEq, Debug)]
pub enum Marca {
    Actual(String), // la rama donde se está parado
    Rama(String),
    Remota(String),
    Tag(String),
}

pub fn marcas(refs: &str) -> Vec<Marca> {
    let una = |r: &str| match (r.strip_prefix("HEAD -> "), r.strip_prefix("tag: ")) {
        (Some(n), _) => Marca::Actual(n.into()),
        (_, Some(n)) => Marca::Tag(n.into()),
        _ if r == "HEAD" => Marca::Actual(r.into()),
        // Las ramas propias también pueden llevar barra (feat/algo): remota es la que empieza con el nombre del remoto.
        _ if r.starts_with("origin/") || r.starts_with("upstream/") => Marca::Remota(r.into()),
        _ => Marca::Rama(r.into()),
    };
    refs.split(", ").filter(|r| !r.is_empty() && *r != "origin/HEAD").map(una).collect()
}

pub fn coincide(c: &Commit, filtro: &str) -> bool {
    let f = filtro.trim().to_lowercase();
    f.is_empty()
        || [&c.subject, &c.hash, &c.author, &c.refs]
            .iter()
            .any(|x| x.to_lowercase().contains(&f))
}

/// Los cambios vistos desde una carpeta, que puede no ser la raíz del repo: la letra de cada archivo y cuántos hay en cada carpeta.
#[derive(Default, PartialEq)]
pub struct Marcas {
    pub archivos: HashMap<String, String>,
    pub carpetas: HashMap<String, usize>,
}

pub fn marcas_en(r: &Repo, carpeta: &str) -> Marcas {
    let mut m = Marcas::default();
    let (raiz, carpeta) = (r.root.trim_end_matches('/'), carpeta.trim_end_matches('/'));
    let Some(antes) = carpeta
        .strip_prefix(raiz)
        .filter(|a| r.repo && (a.is_empty() || a.starts_with('/')))
    else {
        return m;
    };
    let antes = match antes.trim_start_matches('/') {
        "" => String::new(),
        a => format!("{a}/"),
    };
    for a in &r.files {
        let Some(suya) = a.path.strip_prefix(&antes) else { continue };
        let letra = match a.kind.as_str() {
            "untracked" => "U",
            "conflict" => "C",
            _ if a.y != "." => &a.y,
            _ => &a.x,
        };
        m.archivos.insert(suya.to_string(), letra.to_string());
        for (i, _) in suya.match_indices('/').filter(|(i, _)| i + 1 < suya.len()) {
            *m.carpetas.entry(suya[..i].to_string()).or_default() += 1;
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(path: &str, x: &str, y: &str, kind: &str) -> Archivo {
        Archivo {
            path: path.into(),
            x: x.into(),
            y: y.into(),
            kind: kind.into(),
            ..Default::default()
        }
    }
    fn c(h: &str, padres: &[&str]) -> Commit {
        Commit {
            hash: h.into(),
            parents: padres.iter().map(|p| p.to_string()).collect(),
            ..Default::default()
        }
    }

    #[test]
    fn un_archivo_puede_estar_en_stage_y_en_cambios() {
        let x = a("a.rs", "M", "M", "change");
        let en: Vec<_> = Grupo::TODOS.into_iter().filter(|g| g.tiene(&x)).collect();
        assert_eq!(en, [Grupo::Stage, Grupo::Cambios]);
        assert!(!Grupo::Cambios.tiene(&a("b", "U", "U", "conflict")));
    }

    #[test]
    fn sacar_un_renombrado_de_stage_nombra_las_dos_rutas() {
        let mut x = a("nuevo", "R", ".", "rename");
        x.orig = "viejo".into();
        assert_eq!(rutas(&x, Grupo::Stage), ["nuevo", "viejo"]);
        assert_eq!(rutas(&x, Grupo::Cambios), ["nuevo"]);
    }

    #[test]
    fn el_arbol_junta_carpetas_de_un_solo_hijo() {
        let r = ["src/app/core/a.rs", "src/app/core/b.rs", "leeme.md", "año nuevo/x"];
        let ver = |cerradas: &[&str]| {
            let c = cerradas.iter().map(|x| x.to_string()).collect();
            let linea = |r: Rama| match r {
                Rama::Carpeta { nivel, nombre, .. } => format!("{nivel}{nombre}/"),
                Rama::Archivo { nivel, nombre, cual } => format!("{nivel}{nombre}={cual}"),
            };
            arbol(r.iter().copied().enumerate(), &c).into_iter().map(linea).collect::<Vec<_>>()
        };
        assert_eq!(
            ver(&[]),
            ["0año nuevo/", "1x=3", "0src/app/core/", "1a.rs=0", "1b.rs=1", "0leeme.md=2"]
        );
        assert_eq!(ver(&["src/app/core"]), ["0año nuevo/", "1x=3", "0src/app/core/", "0leeme.md=2"]);
    }

    #[test]
    fn el_grafo_abre_y_cierra_carriles() {
        // m une a y b, que salen de r.
        let v = carriles(&[c("m", &["a", "b"]), c("a", &["r"]), c("b", &["r"]), c("r", &[])]);
        assert_eq!((v[0].propio, v[0].viene, v[0].salen.clone()), (0, false, vec![1]));
        assert_eq!((v[1].propio, v[1].pasan.clone()), (0, vec![1]));
        assert_eq!((v[2].propio, v[2].pasan.clone()), (1, vec![0]));
        assert_eq!((v[3].propio, v[3].llegan.clone(), v[3].sigue), (0, vec![1], false));
        assert_eq!(ancho(&v), 2);
        // Una rama suelta usa el carril que quedó libre.
        assert_eq!(carriles(&[c("x", &[]), c("y", &[])])[1].propio, 0);
    }

    #[test]
    fn distingue_ramas_propias_remotas_y_tags() {
        use Marca::*;
        let v = marcas("HEAD -> feat/x, tag: v1, origin/main, origin/HEAD, fix/y");
        assert_eq!(
            v,
            [
                Actual("feat/x".into()),
                Tag("v1".into()),
                Remota("origin/main".into()),
                Rama("fix/y".into())
            ]
        );
        assert!(marcas("").is_empty());
    }

    #[test]
    fn las_marcas_salen_de_la_carpeta_de_la_sesion() {
        let r = Repo {
            repo: true,
            root: "/r".into(),
            files: vec![
                a("app/src/a.rs", ".", "M", "change"),
                a("otra/b", ".", "M", "change"),
                a("app/n", "?", "?", "untracked"),
            ],
            ..Default::default()
        };
        let m = marcas_en(&r, "/r/app/");
        assert_eq!(m.archivos.len(), 2);
        assert_eq!((m.archivos["src/a.rs"].as_str(), m.archivos["n"].as_str()), ("M", "U"));
        assert_eq!(m.carpetas["src"], 1);
        assert!(
            marcas_en(&r, "/rr").archivos.is_empty(),
            "una carpeta de nombre parecido no es del repo"
        );
    }
}
