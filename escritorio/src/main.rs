//! Ventana de escritorio nativa de Claude Manager. Es otro cliente del mismo servidor: las sesiones viven allá.
// Sin esto Windows abre una consola negra atrás de la ventana.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[macro_use]
mod idioma; // primero: sus macros valen en lo que viene después

mod api;
mod campo;
mod chat;
mod conexion;
mod derecho;
mod deslizador;
mod dialogo;
mod eleccion;
mod elemento;
mod enlaces;
mod escrito;
mod fecha;
mod jira;
mod local;
mod medida;
mod menu;
mod microfono;
mod modal;
mod modelos;
mod nueva;
mod piezas;
mod portapapeles;
mod prs;
mod remoto;
mod selector;
mod sistema;
mod tabla;
mod tema;
mod terminal;
mod texto;
mod tty7;
mod ventana;
mod visor;
mod voz;

use std::{borrow::Cow, path::PathBuf, time::Instant};

use anyhow::{Result, bail};
use gpui::{App, AppContext, AssetSource, Bounds, QuitMode, SharedString, TaskExt, TitlebarOptions, WindowBounds, WindowOptions, px, size};

struct Recursos;
macro_rules! iconos {
    ($p:expr, $($n:literal),+) => {
        match $p { $(concat!("iconos/", $n, ".svg") => Some(Cow::Borrowed(include_bytes!(concat!("../recursos/iconos/", $n, ".svg")).as_slice())),)+ _ => None }
    };
}
impl AssetSource for Recursos {
    fn load(&self, ruta: &str) -> Result<Option<Cow<'static, [u8]>>> {
        Ok(iconos!(
            ruta,
            "abajo",
            "derecha",
            "rama",
            "repo",
            "carpeta",
            "terminal",
            "mas",
            "buscar",
            "tilde",
            "carpeta-nueva",
            "fijar",
            "charla",
            "panel",
            "claude",
            "orquesta",
            "escudo",
            "worktree",
            "tarjeta",
            "grilla",
            "microfono",
            "conversar",
            "vscode",
            "foco",
            "desfoco",
            "reloj",
            "bifurcar",
            "reiniciar",
            "cerrar",
            "puntos",
            "chip",
            "copiar",
            "lapiz",
            "mover",
            "opciones",
            "robot",
            "afuera",
            "persona",
            "ojo",
            "borrar",
            "pegar",
            "seleccion",
            "enviar",
            "parar",
            "bajar",
            "letra",
            "mano",
            "escudo-si",
            "archivo",
            "nota",
            "tareas",
            "ficha",
            "traer",
            "menos",
            "lateral",
            "pc",
            "celular",
            "info",
            "pr",
            "campana",
            "columnas",
            "alerta",
            "izquierda",
            "ajustes"
        ))
    }
    fn list(&self, _: &str) -> Result<Vec<SharedString>> {
        Ok(vec![])
    }
}

struct Opciones {
    puerto: u16,
    runtime: Option<PathBuf>,
    sesion: Option<String>, // la que se abre al arrancar
    remoto: Option<String>, // el nombre de otra PC: se entra por SSH
}

fn opciones() -> Result<Opciones> {
    let mut o = Opciones {
        puerto: 8790,
        runtime: None,
        sesion: None,
        remoto: None,
    };
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match (a.as_str(), args.next()) {
            ("--puerto", Some(v)) => o.puerto = v.parse()?,
            ("--runtime", Some(v)) => o.runtime = Some(v.into()),
            ("--sesion", Some(v)) => o.sesion = Some(v),
            ("--remoto", Some(v)) => o.remoto = Some(v),
            _ => bail!(tr!(
                "Uso: claude-manager-escritorio [--puerto 8790] [--runtime CARPETA] [--sesion ID] [--remoto NOMBRE]"
            )),
        }
    }
    Ok(o)
}

/// El servidor de esta PC o el de otra, con su túnel.
fn conectar(o: &Opciones) -> Result<(api::Servidor, Option<remoto::Conexion>)> {
    let Some(nombre) = &o.remoto else {
        return Ok((api::Servidor::abrir(o.puerto, o.runtime.clone())?, None));
    };
    let c = remoto::conectar(nombre)?;
    Ok((c.serv.clone(), Some(c)))
}

/// Le cuenta a la ventana que abrió esta cómo le fue. Si ya no está, no hay a quién contarle.
fn contestar(linea: &str) {
    use std::io::Write;
    writeln!(std::io::stdout(), "{linea}").ok();
}

fn main() {
    #[cfg(windows)]
    local::limpiar_entorno();
    let inicio = Instant::now();
    idioma::poner(""); // hasta leer los ajustes, el del sistema
    let hecho = opciones().and_then(|o| Ok((conectar(&o)?, o.sesion, o.remoto.is_some())));
    let ((serv, tunel), sesion, es_remota) = match hecho {
        Ok(x) => x,
        Err(e) => {
            let e = format!("{e:#}").replace('\n', " ");
            contestar(&format!("error: {e}"));
            eprintln!("{e}");
            std::process::exit(1);
        }
    };
    let titulo = remoto::otra().map_or("Claude Manager".into(), |o| format!("{} · Claude Manager", o.nombre));
    // Lo primero que hace falta dibujar se pide mientras arranca el motor gráfico, no después.
    let previo = std::thread::spawn({
        let serv = serv.clone();
        move || (serv.leer("/api/settings"), serv.leer("/api/state"), serv.leer("/api/profiles"))
    });
    gpui_platform::application()
        .with_assets(Recursos)
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(move |cx: &mut App| {
            let (ajustes, estado, cuentas) = previo.join().expect("el pedido inicial no entra en pánico");
            if let Err(e) = &estado {
                eprintln!("El servidor no respondió: {e:#}");
                std::process::exit(1);
            }
            let ajustes: api::Ajustes = ajustes.unwrap_or_default();
            idioma::poner(&ajustes.lang);
            tema::aplicar(&ajustes, cx);
            let limites = Bounds::centered(None, size(px(1280.), px(800.)), cx);
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(limites)),
                    titlebar: Some(TitlebarOptions {
                        title: Some(titulo.into()),
                        ..Default::default()
                    }),
                    app_id: Some("claude-manager-nativa".into()),
                    window_min_size: Some(size(px(640.), px(400.))),
                    ..Default::default()
                },
                move |window, cx| {
                    cx.new(|cx| {
                        let mut v = ventana::Ventana::new(
                            serv,
                            ajustes,
                            estado.unwrap_or_default(),
                            cuentas.unwrap_or_default(),
                            inicio,
                            window,
                            cx,
                        );
                        if let Some(id) = sesion {
                            v.elegir(id, window, cx);
                        }
                        if let Some(c) = tunel {
                            v.seguir_tunel(c, cx);
                        }
                        v
                    })
                },
            )
            .detach_and_log_err(cx);
            cx.activate(true);
            if es_remota {
                contestar("lista");
            }
        });
}
