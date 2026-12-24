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

impl Ventana {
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
