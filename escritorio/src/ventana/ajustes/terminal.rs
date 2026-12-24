//! La letra y el cursor de la terminal, y la carpeta de las sesiones nuevas.
use super::*;
use crate::{
    medida::med,
    menu::Item,
    piezas::{Llave, ajuste, chico, desplegable, llave, segmento, subtitulo},
    tema::{FUENTES, hsla},
};

pub(super) const PARPADEO: &str = "parpadeo";
const TAMANOS: std::ops::RangeInclusive<f32> = 10.0..=22.0; // lo que acepta el servidor
const HISTORIALES: [usize; 4] = [2000, 8000, 20_000, 50_000];
const CURSORES: [(&str, &str); 3] = [("block", "Bloque"), ("bar", "Barra"), ("underline", "Subrayado")];

fn con_miles(n: usize) -> String {
    if n < 1000 {
        n.to_string()
    } else {
        let coma = if crate::idioma::ingles() { ',' } else { '.' };
        format!("{}{coma}{:03}", n / 1000, n % 1000)
    }
}

/// Cómo queda la letra elegida, con los colores de la terminal.
fn muestra(t: &Tema) -> Div {
    let ansi = |i: usize| hsla(t.ansi[i]);
    // Lo que más confunde al elegir una letra de código: 0 y O, 1, l e I, y los símbolos.
    div()
        .flex_none()
        .my_2()
        .px_4()
        .py_3()
        .rounded_md()
        .border_1()
        .border_color(t.linea)
        .overflow_hidden()
        .bg(hsla(t.term_fondo))
        .text_color(hsla(t.term_texto))
        .font(t.fuente.clone())
        .text_size(t.tamano)
        .child(
            div()
                .flex()
                .gap_3()
                .child(div().text_color(ansi(2)).child("❯"))
                .child("git commit -m")
                .child(div().text_color(ansi(3)).child("\"0O 1lI {} => != áéñ\"")),
        )
        .child(div().text_color(ansi(4)).child(tr!("2 archivos cambiados, 14 líneas")))
}

impl Ventana {
    pub(super) fn ajustes_terminal(&self, d: &Datos, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.global::<Tema>();
        let a = &self.ajustes;
        let paso = |id: &'static str, ic: &'static str, ayuda: &'static str, cuanto: f32| {
            let puede = TAMANOS.contains(&(a.font_size + cuanto));
            accion(id, ic, if puede { t.texto } else { t.tenue }, t)
                .tooltip(cartel(ayuda))
                .when(puede, |d| {
                    d.on_click(cx.listener(move |v, _, _, cx| v.pintar(|a| a.font_size += cuanto, cx)))
                })
        };
        let tamano = div()
            .flex()
            .items_center()
            .gap_1()
            .child(paso("aj-menos", "menos", tr!("Más chica"), -1.))
            .child(div().w(med(48.)).flex().justify_center().child(format!("{} px", a.font_size)))
            .child(paso("aj-mas", "mas", tr!("Más grande"), 1.));
        let cursores = CURSORES.map(|(k, n)| {
            segmento(k, tr!(n), 0, a.cursor_style == k, t)
                .on_click(cx.listener(move |v, _, _, cx| v.pintar(|a| a.cursor_style = k.into(), cx)))
        });
        let cursor = div()
            .flex()
            .w(med(270.))
            .h(med(32.))
            .p(med(2.))
            .rounded_lg()
            .border_1()
            .border_color(t.linea)
            .children(cursores);
        let parpadeo = Llave {
            titulo: tr!("El cursor parpadea"),
            detalle: tr!("Solo en la terminal donde estás escribiendo. Después de un rato sin tocar nada queda fijo.").into(),
            si: a.cursor_blink,
            activa: true,
            color: t.acento,
        };
        let cambiar_parpadeo = cx.listener(|v, _, _, cx| v.pintar(|a| a.cursor_blink = !a.cursor_blink, cx));
        let historial = desplegable("aj-historial", "", trf!("{} líneas", "{} lines", con_miles(a.scrollback)), t).on_click(cx.listener(
            |v, e: &gpui::ClickEvent, window, cx| {
                let items = HISTORIALES
                    .map(|n| {
                        let poner = move |v: &mut Self, _: &mut Window, cx: &mut Context<Self>| v.pintar(|a| a.scrollback = n, cx);
                        Item::new(trf!("{} líneas", "{} lines", con_miles(n)), poner).marcado(v.ajustes.scrollback == n)
                    })
                    .into();
                v.abrir_menu(tr!("Historial").into(), items, e.position(), window, cx);
            },
        ));
        let carpeta = d.default_cwd.clone();
        let sin = carpeta.is_empty();
        let cambiar = chico("aj-carpeta", if sin { tr!("Elegir…") } else { tr!("Cambiar…") }, t)
            .on_click(cx.listener(move |v, _, window, cx| v.cambiar_carpeta(&carpeta, window, cx)));
        let donde = if sin {
            tr!("Sin elegir: se usa la de la sesión que estés mirando.").into()
        } else {
            corta(&d.default_cwd)
        };
        div()
            .flex()
            .flex_col()
            .px_5()
            .child(muestra(t))
            .child(ajuste(tr!("Fuente"), "", self.elegir_fuente(cx), t))
            .child(ajuste(tr!("Tamaño"), "", tamano, t))
            .child(ajuste("Cursor", "", cursor, t))
            .child(llave(parpadeo, &self.pantalla.focos[PARPADEO], window, t, cambiar_parpadeo))
            .child(ajuste(
                tr!("Historial"),
                tr!("Cuánto se puede subir en cada terminal. Más líneas, más memoria. Vale para las que se abran desde ahora."),
                historial,
                t,
            ))
            .child(subtitulo(tr!("Sesiones nuevas")))
            .child(ajuste(tr!("Carpeta donde arrancan"), donde, cambiar, t))
            .into_any_element()
    }

    fn elegir_fuente(&self, cx: &Context<Self>) -> Stateful<Div> {
        let t = cx.global::<Tema>();
        let fuente = FUENTES
            .iter()
            .find(|f| f.0 == self.ajustes.font_family)
            .map_or(tr!("La del sistema"), |f| f.1);
        desplegable("aj-fuente", "", fuente, t).on_click(cx.listener(|v, e: &gpui::ClickEvent, window, cx| {
            let items = FUENTES
                .iter()
                .map(|(k, n)| {
                    Item::new(*n, move |v: &mut Self, _: &mut Window, cx: &mut Context<Self>| {
                        v.pintar(|a| a.font_family = k.to_string(), cx)
                    })
                    .marcado(v.ajustes.font_family == *k)
                })
                .collect();
            v.abrir_menu(tr!("Fuente de la terminal").into(), items, e.position(), window, cx);
        }))
    }

    fn cambiar_carpeta(&mut self, actual: &str, window: &mut Window, cx: &mut Context<Self>) {
        let armar = |f: &Formulario, cx: &App| -> Result<Trabajo, SharedString> {
            let cuerpo = json!({"defaultCwd": f.valor("carpeta", cx)});
            Ok(Box::new(move |s| s.pedir::<Value>("PUT", "/api/settings", cuerpo)))
        };
        let f = cx.new(|cx| {
            Formulario::new(
                tr!("Carpeta de las sesiones nuevas"),
                tr!("Guardar"),
                armar,
                Self::al_guardar(tr!("Carpeta guardada")),
                cx,
            )
            .texto(tr!("Vacía, cada sesión nueva arranca en la carpeta de la que estés mirando."))
            .campo("carpeta", tr!("Carpeta"), "~/code", &corta(actual), cx)
        });
        self.abrir_formulario(f, window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn los_miles_llevan_punto() {
        assert_eq!([500, 8000, 50_250].map(con_miles), ["500", "8.000", "50.250"]);
    }
}
