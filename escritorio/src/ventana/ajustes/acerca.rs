//! Qué es esto, qué versión está corriendo y con qué está hecho.
use std::sync::{Arc, OnceLock};

use gpui::{Image, ImageFormat, img};

use super::*;
use crate::piezas::{ajuste, chico, subtitulo};

const CODIGO: &str = "https://github.com/luchoespejo/claude-manager";
const DESCARGAS: &str = "https://github.com/luchoespejo/claude-manager/releases";

/// Nombre, para qué se usa acá y su licencia.
const PIEZAS: [(&str, &str, &str); 6] = [
    ("GPUI", "El motor que dibuja la ventana, de los autores de Zed.", "Apache-2.0"),
    ("Alacritty", "El motor de las terminales.", "Apache-2.0"),
    ("tty7", "El teclado y los caracteres de recuadro de las terminales.", "Apache-2.0"),
    (
        "Go y Rust",
        "Los lenguajes del servidor y de esta ventana.",
        "BSD-3-Clause · MIT o Apache-2.0",
    ),
    ("Flutter", "La app del celular.", "BSD-3-Clause"),
    (
        "Figtree y las letras de la terminal",
        "Vienen incluidas, sin pedir nada a internet.",
        "OFL 1.1, entre otras",
    ),
];

/// Lo que contesta el servidor de sí mismo.
#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub(super) struct Compilado {
    version: String, // vacía si no es una versión publicada
    commit: String,
    sistema: String,
}

impl Compilado {
    fn esta() -> Self {
        Self {
            version: env!("CM_VERSION").into(),
            commit: env!("CM_COMMIT").into(),
            sistema: format!("{}/{}", std::env::consts::OS, std::env::consts::ARCH),
        }
    }

    fn contar(&self) -> String {
        match (self.version.as_str(), self.commit.as_str()) {
            ("", "") => tr!("Sin número de versión").into(),
            ("", c) => trf!("En desarrollo ({c})", "Development build ({c})"),
            (v, "") => v.into(),
            (v, c) => format!("{v} ({c})"),
        }
    }
}

fn emblema() -> Arc<Image> {
    static IMAGEN: OnceLock<Arc<Image>> = OnceLock::new();
    let leer = || {
        let png = include_bytes!("../../../../internal/web/static/icons/icon-192.png");
        Arc::new(Image::from_bytes(ImageFormat::Png, png.to_vec()))
    };
    IMAGEN.get_or_init(leer).clone()
}

impl Ventana {
    pub(super) fn leer_acerca(&self, cx: &mut Context<Self>) {
        let s = self.serv.clone();
        let t = cx.background_executor().spawn(async move { s.leer("/api/about") });
        cx.spawn(async move |this, cx| {
            // Un servidor de antes de que existiera esto no contesta: se dice, no es una falla.
            let r = t.await.ok();
            this.update(cx, |v, cx| {
                v.pantalla.servidor = Some(r);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn ajustes_acerca(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.global::<Tema>();
        let ventana = Compilado::esta();
        let servidor = match &self.pantalla.servidor {
            None => tr!("Consultando…").to_string(),
            Some(None) => tr!("Es anterior a esta ventana. Se actualiza instalando la versión nueva y reiniciándolo.").into(),
            Some(Some(c)) => format!("{} · {}", c.contar(), c.sistema),
        };
        let novedad = match &self.publicada {
            Some(n) => trf!(
                "Hay una versión nueva: {n}. Ahí está qué trae y cómo actualizar.",
                "There's a new version: {n}. See what it brings and how to update."
            ),
            None => tr!("Qué trajo cada versión y sus instaladores.").into(),
        };
        let de_ventana = format!("{} · {}", ventana.contar(), ventana.sistema);
        let datos = trf!(
            "Claude Manager\nVentana: {de_ventana}\nServidor: {servidor}",
            "Claude Manager\nWindow: {de_ventana}\nServer: {servidor}"
        );
        let copiar = chico("ac-copiar", tr!("Copiar"), t).on_click(cx.listener(move |v, _, _, cx| v.copiar(&datos, cx)));
        let ver = chico("ac-versiones", tr!("Ver versiones"), t).on_click(cx.listener(|v, _, _, cx| v.abrir_en("browser", DESCARGAS, cx)));
        let codigo = chico("ac-codigo", tr!("Ver código"), t).on_click(cx.listener(|v, _, _, cx| v.abrir_en("browser", CODIGO, cx)));
        let presenta = div()
            .flex()
            .items_center()
            .gap_4()
            .pb_5()
            .child(img(emblema()).size(med(64.)).flex_none().rounded_lg())
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(div().text_size(med(20.)).font_weight(FontWeight::SEMIBOLD).child("Claude Manager"))
                    .child(tr!("Todas tus cuentas de Claude Code en una sola ventana, y en tu bolsillo."))
                    .child(div().pt_1().text_color(t.apagado).child(tr!(
                        "Hecho por luchoespejo. Es un proyecto independiente, no un producto de Anthropic."
                    ))),
            );
        let piezas = PIEZAS
            .iter()
            .map(|(nombre, para, licencia)| ajuste(tr!(nombre), tr!(para), div().text_color(t.apagado).child(tr!(licencia)), t));
        div()
            .flex()
            .flex_col()
            .px_5()
            .child(presenta)
            .child(ajuste(tr!("Esta ventana"), de_ventana, copiar, t))
            .child(ajuste(tr!("El servidor"), servidor, div(), t))
            .child(ajuste(tr!("Descargas y novedades"), novedad, ver, t))
            .child(ajuste(
                tr!("Código fuente"),
                tr!("Software libre, con licencia AGPL-3.0."),
                codigo,
                t,
            ))
            .child(subtitulo(tr!("Hecho con")))
            .children(piezas)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dice_si_es_una_version_publicada() {
        let de = |version: &str, commit: &str| {
            let (version, commit) = (version.into(), commit.into());
            Compilado {
                version,
                commit,
                ..Default::default()
            }
            .contar()
        };
        assert_eq!(de("v0.3.0", "43b08dc"), "v0.3.0 (43b08dc)");
        assert_eq!(de("", "43b08dc"), "En desarrollo (43b08dc)");
        assert_eq!(de("", ""), "Sin número de versión");
    }
}
