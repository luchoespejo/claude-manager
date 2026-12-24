//! Un programa abierto sigue con la versión con la que arrancó aunque en el disco ya haya otra. Acá se nota, y se puede pasar a la nueva
//! sin buscar cómo se abría.
use std::{
    path::PathBuf,
    process::{Command, Stdio},
    time::SystemTime,
};

use super::*;
use crate::medida::med;

const CADA: Duration = Duration::from_secs(15);
const AL_ABRIR: Duration = Duration::from_secs(5); // después de lo que hace falta para empezar a trabajar
const CADA_TANTO: Duration = Duration::from_secs(6 * 3600);

/// El programa como estaba al arrancar. La ruta se toma ahí porque en Linux, una vez reemplazado, el sistema ya no la da limpia.
struct Programa {
    ruta: PathBuf,
    de: SystemTime,
}

impl Programa {
    fn este() -> Option<Self> {
        let ruta = std::env::current_exe().ok()?;
        let de = std::fs::metadata(&ruta).and_then(|m| m.modified()).ok()?;
        Some(Self { ruta, de })
    }

    /// Mientras se está copiando puede no estar, o estar a medias: eso no es una versión nueva.
    fn hay_otro(&self) -> bool {
        std::fs::metadata(&self.ruta).is_ok_and(|m| m.len() > 0 && m.modified().is_ok_and(|d| d != self.de))
    }
}

/// Con qué se vuelve a abrir: lo mismo que la primera vez, pero en la sesión que se está mirando.
fn argumentos(de_antes: impl Iterator<Item = String>, sesion: Option<&str>) -> Vec<String> {
    let mut v: Vec<String> = de_antes.collect();
    if let Some(i) = v.iter().position(|a| a == "--sesion") {
        v.drain(i..(i + 2).min(v.len()));
    }
    v.extend(sesion.into_iter().flat_map(|s| ["--sesion".to_string(), s.to_string()]));
    v
}

pub(super) fn vigilar(window: &mut Window, cx: &mut Context<Ventana>) -> Task<()> {
    cx.spawn_in(window, async move |this, cx| {
        let Some(p) = Programa::este() else { return };
        let mut antes = false;
        loop {
            cx.background_executor().timer(CADA).await;
            // Dos veces seguidas: la primera puede agarrar la copia a la mitad.
            let hay = p.hay_otro();
            if hay && antes {
                let ruta = p.ruta.clone();
                this.update(cx, |v, cx| {
                    v.version_nueva = Some(ruta);
                    cx.notify();
                })
                .ok();
                return;
            }
            antes = hay;
        }
    })
}

/// Un número limpio (v0.4.1). Con algo atrás (v0.5.0-beta.1) es anterior a la misma sin nada.
fn numero(v: &str) -> Option<(u32, u32, u32, bool)> {
    let (n, resto) = v.strip_prefix('v')?.split_once('-').unwrap_or((v.strip_prefix('v')?, ""));
    let mut p = n.split('.').map(|x| x.parse().ok());
    let r = (p.next()??, p.next()??, p.next()??, resto.is_empty());
    p.next().is_none().then_some(r)
}

/// Si esta ventana no es una versión publicada, no hay con qué comparar y no se avisa nada.
fn mas_nueva(otra: &str, esta: &str) -> bool {
    matches!((numero(otra), numero(esta)), (Some(o), Some(e)) if o > e)
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Publicada {
    latest: String, // vacía si no se sabe, o si el servidor es de antes
}

/// El que le pregunta a internet es el servidor, y guarda la respuesta: acá alcanza con consultarlo de vez en cuando.
pub(super) fn preguntar(s: Servidor, cx: &mut Context<Ventana>) -> Task<()> {
    cx.spawn(async move |this, cx| {
        let mut espera = AL_ABRIR;
        while numero(env!("CM_VERSION")).is_some() {
            cx.background_executor().timer(espera).await;
            espera = CADA_TANTO;
            let s = s.clone();
            let t = cx.background_executor().spawn(async move { s.leer::<Publicada>("/api/version") });
            let Ok(p) = t.await else { continue };
            let nueva = Some(p.latest).filter(|v| mas_nueva(v, env!("CM_VERSION")));
            let sigue = this.update(cx, |v, cx| {
                if v.publicada != nueva {
                    v.publicada = nueva;
                    cx.notify();
                }
            });
            if sigue.is_err() {
                return;
            }
        }
    })
}

impl Ventana {
    /// Va en la fila de Ajustes, en el lugar del atajo: está siempre a la vista y no interrumpe.
    pub(super) fn cartel_publicada(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let nueva = self.publicada.clone()?;
        let t = cx.global::<Tema>();
        let ir = cx.listener(|v, _, window, cx| {
            cx.stop_propagation(); // la fila de abajo abre Ajustes donde había quedado
            v.ver_ajustes_en(ajustes::Seccion::Acerca, window, cx);
        });
        Some(
            div()
                .id("publicada")
                .flex_none()
                .text_size(med(11.))
                .text_color(acercar(t.acento, t))
                .child(trf!("{nueva} disponible", "{nueva} available"))
                .tooltip(cartel(tr!("Hay una versión nueva: ver qué trae")))
                .on_click(ir)
                .into_any_element(),
        )
    }

    pub(super) fn boton_version(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        self.version_nueva.as_ref()?;
        let t = cx.global::<Tema>();
        let encima = t.encima;
        Some(
            div()
                .id("version-nueva")
                .flex()
                .flex_none()
                .items_center()
                .gap_2()
                .h(med(28.))
                .px_2()
                .rounded_md()
                .border_1()
                .border_color(t.acento)
                .cursor_pointer()
                .hover(move |d| d.bg(encima))
                .child(icono("reiniciar", acercar(t.acento, t)))
                .child(tr!("Versión nueva"))
                .tooltip(cartel(tr!(
                    "Reabrir esta ventana con la versión nueva. Las sesiones siguen como están."
                )))
                .on_click(cx.listener(|v, _, _, cx| v.reabrir(cx)))
                .into_any_element(),
        )
    }

    fn reabrir(&mut self, cx: &mut Context<Self>) {
        let Some(ruta) = self.version_nueva.clone() else { return };
        if !self.al_cerrar(cx) {
            return;
        }
        let hecho = Command::new(ruta)
            .args(argumentos(std::env::args().skip(1), self.elegida.as_deref()))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        match hecho {
            Ok(_) => cx.quit(),
            Err(e) => self.avisar(
                trf!("No se pudo abrir la versión nueva: {e}", "Couldn't open the new version: {e}"),
                cx,
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn se_reabre_igual_y_en_la_misma_sesion() {
        let de = |v: &[&str], s| argumentos(v.iter().map(|x| x.to_string()), s).join(" ");
        assert_eq!(de(&["--puerto", "8790"], Some("b")), "--puerto 8790 --sesion b");
        assert_eq!(de(&["--sesion", "a", "--remoto", "otra"], Some("b")), "--remoto otra --sesion b");
        assert_eq!(de(&["--puerto", "8790", "--sesion"], None), "--puerto 8790");
    }

    #[test]
    fn avisa_solo_si_la_publicada_es_mas_nueva() {
        assert!(mas_nueva("v0.10.0", "v0.9.3"));
        assert!(mas_nueva("v0.5.0", "v0.5.0-beta.1"));
        assert!(!mas_nueva("v0.4.1", "v0.4.1"));
        assert!(!mas_nueva("v0.4.0", "v0.4.1"));
        assert!(!mas_nueva("v0.5.0", ""), "compilada a mano: no hay con qué comparar");
        assert!(!mas_nueva("", "v0.4.1"));
        assert!(!mas_nueva("v0.5.0.1", "v0.4.1"));
    }

    #[test]
    fn se_nota_que_cambio_el_archivo() {
        let ruta = std::env::temp_dir().join(format!("cm-version-{}", std::process::id()));
        std::fs::write(&ruta, "uno").unwrap();
        let p = Programa {
            de: std::fs::metadata(&ruta).unwrap().modified().unwrap(),
            ruta: ruta.clone(),
        };
        assert!(!p.hay_otro());
        std::fs::File::options()
            .write(true)
            .open(&ruta)
            .unwrap()
            .set_modified(p.de + CADA)
            .unwrap();
        assert!(p.hay_otro());
        std::fs::remove_file(&ruta).unwrap();
        assert!(!p.hay_otro(), "si no está, no hay con qué reabrir");
    }
}
