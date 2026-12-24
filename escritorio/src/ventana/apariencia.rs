//! Elegir los colores. Se abre como los demás desplegables de arriba, sin oscurecer lo de atrás: la ventana entera es la vista previa.
use super::*;
use crate::{
    medida::med,
    menu::Item,
    piezas::{chico, desplegable},
    tema::{self, Muestra, OTROS, PRINCIPALES, TERMINALES, tinta_sobre},
};

const POR_FILA: usize = 4;
const TAMANOS: [u32; 7] = [80, 90, 100, 110, 125, 140, 150];
/// Con las flechas se pasa por varios temas seguidos: se guarda el último.
const PAUSA: Duration = Duration::from_millis(250);
/// Cada idioma se nombra en el suyo, para encontrarlo aunque la ventana esté en el otro.
const IDIOMAS: [(&str, &str); 3] = [("", "El del sistema"), ("es", "Español"), ("en", "English")];
const ACENTOS: [(&str, &str); 8] = [
    ("#5b9dff", "Azul"),
    ("#2aa198", "Turquesa"),
    ("#4caf7a", "Verde"),
    ("#e0a93b", "Ámbar"),
    ("#f0834a", "Naranja"),
    ("#e5647a", "Coral"),
    ("#d96bb0", "Rosa"),
    ("#9a7bf0", "Violeta"),
];

fn nombre_terminal(clave: &str) -> Option<&'static str> {
    TERMINALES.iter().find(|x| x.0 == clave).map(|x| tr!(x.1))
}

impl Ventana {
    pub(super) fn abrir_apariencia(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.mostrar_mas_temas();
        self.abrir_panel(Panel::Apariencia, window, cx);
    }

    /// El elegido tiene que verse aunque sea de los que están plegados.
    pub(super) fn mostrar_mas_temas(&mut self) {
        self.mas_temas |= OTROS.iter().any(|x| x.0 == self.ajustes.theme);
    }

    /// Lo que se cambió desde otra ventana. No pisa lo que se está cambiando acá y todavía no se guardó.
    pub(super) fn ajustes_de_afuera(&mut self, a: Ajustes, cx: &mut Context<Self>) {
        if self.guarda_tema.as_ref().is_some_and(|t| !t.is_ready()) {
            return;
        }
        if a.cambios(&self.ajustes) != json!({}) {
            tema::cambiar(&a, cx);
        }
        (self.ajustes, self.ajustes_guardados) = (a.clone(), a);
    }

    fn temas_a_la_vista(&self) -> impl Iterator<Item = &'static (&'static str, &'static str)> {
        PRINCIPALES.iter().chain(OTROS.iter().filter(|_| self.mas_temas))
    }

    /// Las flechas recorren la grilla y van aplicando. Devuelve si la tecla era para esto.
    pub(super) fn tecla_apariencia(&mut self, tecla: &str, cx: &mut Context<Self>) -> bool {
        let claves: Vec<_> = self.temas_a_la_vista().map(|x| x.0).collect();
        let i = claves.iter().position(|k| *k == self.ajustes.theme).unwrap_or(0);
        let a = match tecla {
            "left" => i.checked_sub(1),
            "right" => Some(i + 1),
            "up" => i.checked_sub(POR_FILA),
            "down" => Some(i + POR_FILA),
            _ => return false,
        };
        if let Some(k) = a.and_then(|a| claves.get(a)) {
            self.pintar(|a| a.theme = k.to_string(), cx);
        }
        true
    }

    /// Cambia ya y guarda enseguida. Si el servidor no lo acepta, vuelve a lo último guardado.
    pub(super) fn pintar(&mut self, cambio: impl FnOnce(&mut Ajustes), cx: &mut Context<Self>) {
        cambio(&mut self.ajustes);
        tema::cambiar(&self.ajustes, cx);
        cx.notify();
        let serv = self.serv.clone();
        self.guarda_tema = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(PAUSA).await;
            let Ok((a, cuerpo)) = this.update(cx, |v, _| (v.ajustes.clone(), v.ajustes.cambios(&v.ajustes_guardados))) else {
                return;
            };
            let r = cx
                .background_executor()
                .spawn(async move { serv.enviar("PUT", "/api/settings", cuerpo) })
                .await;
            this.update(cx, |v, cx| match r {
                Ok(()) => v.ajustes_guardados = a,
                Err(e) => {
                    v.ajustes = v.ajustes_guardados.clone();
                    tema::cambiar(&v.ajustes, cx);
                    v.avisar(trf!("No se pudo guardar: {e:#}", "Couldn't save: {e:#}"), cx);
                }
            })
            .ok();
        }));
    }

    pub(super) fn apariencia(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let t = cx.global::<Tema>();
        let grilla = |temas: &'static [(&'static str, &'static str)]| {
            div()
                .grid()
                .grid_cols(POR_FILA as u16)
                .gap_3()
                .px_5()
                .py_2()
                .flex_none()
                .children(temas.iter().map(|(k, n)| self.tarjeta_tema(k, tr!(n), cx)))
        };
        let mas = div()
            .id("mas-temas")
            .flex()
            .flex_none()
            .items_center()
            .gap_2()
            .h(med(32.))
            .px_5()
            .cursor_pointer()
            .text_color(t.apagado)
            .hover(|d| d.text_color(t.texto))
            .child(icono(if self.mas_temas { "abajo" } else { "derecha" }, t.apagado))
            .child(tr!("Más temas"))
            .on_click(cx.listener(|v, _, _, cx| {
                v.mas_temas = !v.mas_temas;
                cx.notify();
            }));
        let mut v = vec![grilla(&PRINCIPALES).into_any_element(), mas.into_any_element()];
        if self.mas_temas {
            v.push(grilla(&OTROS).into_any_element());
        }
        v.push(self.propios(cx).into_any_element());
        v
    }

    fn tarjeta_tema(&self, clave: &'static str, nombre: &'static str, cx: &Context<Self>) -> impl IntoElement + use<> {
        let t = cx.global::<Tema>();
        let elegido = self.ajustes.theme == clave;
        let borde = t.apagado;
        div()
            .id(clave)
            .flex()
            .flex_col()
            .gap_1()
            .cursor_pointer()
            .child(
                // El borde está siempre: marcarlo no corre nada.
                div()
                    .p(med(2.))
                    .rounded_lg()
                    .border_2()
                    .border_color(if elegido { t.acento } else { gpui::transparent_black() })
                    .when(!elegido, |d| d.hover(move |d| d.border_color(borde.opacity(0.5))))
                    .child(miniatura(tema::muestra(clave))),
            )
            .child(
                div()
                    .px_1()
                    .truncate()
                    .text_size(med(12.))
                    .text_color(if elegido { t.texto } else { t.apagado })
                    .child(nombre),
            )
            .on_click(cx.listener(move |v, _, _, cx| v.pintar(|a| a.theme = clave.into(), cx)))
    }

    /// Lo que se eligió aparte del tema. Como no cambia al cambiar de tema, tiene que verse.
    fn propios(&self, cx: &mut Context<Self>) -> Div {
        let t = cx.global::<Tema>();
        let a = &self.ajustes;
        let del_tema = tema::muestra(&a.theme).acento;
        let punto = |clave: SharedString, nombre: String, c: Hsla| {
            let si = a.accent.eq_ignore_ascii_case(&clave);
            let nuevo = clave.to_string();
            div()
                .id(SharedString::from(format!("acento-{clave}")))
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(med(24.))
                .rounded_full()
                .bg(c)
                .cursor_pointer()
                .hover(|d| d.opacity(0.8))
                .when(si, |d| d.child(icono("tilde", tinta_sobre(c))))
                .tooltip(cartel(nombre))
                .on_click(cx.listener(move |v, _, _, cx| v.pintar(|a| a.accent = nuevo.clone(), cx)))
        };
        // Uno elegido en otro lado que no está entre los de acá también se muestra: es el que está puesto.
        let ajeno = !a.accent.is_empty() && !ACENTOS.iter().any(|x| x.0.eq_ignore_ascii_case(&a.accent));
        let acentos = div()
            .flex()
            .items_center()
            .gap_2()
            .child(punto("".into(), tr!("El del tema").into(), del_tema))
            .child(div().w(med(1.)).h(med(16.)).bg(t.linea_flota))
            .children(
                ACENTOS
                    .iter()
                    .map(|(c, n)| punto((*c).into(), tr!(n).to_string(), color(c, t.acento))),
            )
            .when(ajeno, |d| {
                d.child(punto(
                    a.accent.clone().into(),
                    trf!("Elegido antes: {}", "Previously chosen: {}", a.accent),
                    color(&a.accent, t.acento),
                ))
            });
        let terminal = desplegable("term-tema", "", nombre_terminal(&a.term_theme).unwrap_or(tr!("Los del tema")), t)
            .on_click(cx.listener(|v, e: &gpui::ClickEvent, window, cx| v.menu_colores(e.position(), window, cx)));
        let tamano = desplegable("ui-tamano", "", trf!("{} %", "{}%", a.ui_zoom), t)
            .on_click(cx.listener(|v, e: &gpui::ClickEvent, window, cx| v.menu_tamano(e.position(), window, cx)));
        let idioma = IDIOMAS.iter().find(|x| x.0 == a.lang).unwrap_or(&IDIOMAS[0]).1;
        let idioma = desplegable("ui-idioma", "", tr!(idioma), t)
            .on_click(cx.listener(|v, e: &gpui::ClickEvent, window, cx| v.menu_idioma(e.position(), window, cx)));
        let renglon = |rotulo: &'static str, control: AnyElement| {
            div()
                .flex()
                .items_center()
                .h(med(44.))
                .child(div().w(med(150.)).flex_none().text_color(t.apagado).child(rotulo))
                .child(control)
        };
        let nota = match (a.accent.is_empty(), a.term_theme.is_empty()) {
            (true, true) => None,
            (false, true) => Some(tr!("El acento es aparte: no cambia con el tema.")),
            (true, false) => Some(tr!("La terminal es aparte: no cambia con el tema.")),
            (false, false) => Some(tr!("Acento y terminal son aparte: no cambian con el tema.")),
        };
        let volver = nota.map(|_| {
            chico("todo-del-tema", tr!("Usar los del tema"), t).on_click(cx.listener(|v, _, _, cx| {
                v.pintar(
                    |a| {
                        a.accent.clear();
                        a.term_theme.clear();
                    },
                    cx,
                )
            }))
        });
        div()
            .flex()
            .flex_col()
            .flex_none()
            .mt_2()
            .px_5()
            .pt_2()
            .border_t_1()
            .border_color(t.linea_flota)
            .child(renglon(tr!("Idioma"), idioma.into_any_element()))
            .child(renglon(tr!("Tamaño"), tamano.into_any_element()))
            .child(renglon(tr!("Color de acento"), acentos.into_any_element()))
            .child(renglon("Terminal", terminal.into_any_element()))
            // El lugar de la nota está siempre: usarla no achica lo que se está mirando.
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .h(med(44.))
                    .text_size(med(12.))
                    .text_color(t.apagado)
                    .child(div().flex_1().min_w_0().child(nota.unwrap_or(tr!("Todo sale del tema."))))
                    .children(volver),
            )
    }

    /// El de toda la ventana, menos la letra de las terminales, que se elige aparte.
    fn menu_tamano(&mut self, donde: gpui::Point<gpui::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let actual = self.ajustes.ui_zoom;
        let mut todos = TAMANOS.to_vec();
        if !todos.contains(&actual) {
            todos.push(actual); // uno elegido desde otra ventana
            todos.sort_unstable();
        }
        let items = todos
            .into_iter()
            .map(|n| {
                let poner = move |v: &mut Self, _: &mut Window, cx: &mut Context<Self>| v.pintar(|a| a.ui_zoom = n, cx);
                Item::new(trf!("{n} %", "{n}%"), poner).marcado(n == actual)
            })
            .collect();
        self.abrir_menu(tr!("Tamaño de la ventana").into(), items, donde, window, cx);
    }

    fn menu_idioma(&mut self, donde: gpui::Point<gpui::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let items = IDIOMAS
            .iter()
            .map(|(k, n)| {
                let poner = |v: &mut Self, _: &mut Window, cx: &mut Context<Self>| v.pintar(|a| a.lang = (*k).into(), cx);
                Item::new(tr!(n), poner).marcado(self.ajustes.lang == *k)
            })
            .collect();
        self.abrir_menu(tr!("Idioma").into(), items, donde, window, cx);
    }

    fn menu_colores(&mut self, donde: gpui::Point<gpui::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let en_panel = self.panel == Some(Panel::Apariencia);
        let uno = |clave: &'static str, nombre: &'static str| {
            let elegir = move |v: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                v.pintar(|a| a.term_theme = clave.into(), cx);
                if en_panel {
                    v.abrir_apariencia(window, cx);
                } // el menú tomó su lugar: se vuelve a donde se estaba
            };
            Item::new(tr!(nombre), elegir).marcado(self.ajustes.term_theme == clave)
        };
        let items = std::iter::once(uno("", tr!("Los del tema")))
            .chain(TERMINALES.iter().map(|(k, n)| uno(k, n)))
            .collect();
        self.abrir_menu(tr!("Colores de la terminal").into(), items, donde, window, cx);
    }
}

/// La ventana en chico: la lista a la izquierda, una conversación en el medio y los colores de los estados.
fn miniatura(m: Muestra) -> Div {
    let raya = |ancho: f32, c: Hsla| div().w(gpui::relative(ancho)).h(med(4.)).rounded_full().bg(c);
    let punto = |c: Hsla| div().size(med(6.)).flex_none().rounded_full().bg(c);
    let lista = m
        .estados
        .map(|c| div().flex().items_center().gap_1().child(punto(c)).child(raya(0.6, m.apagado)));
    div()
        .flex()
        .h(med(64.))
        .rounded_md()
        .overflow_hidden()
        .border_1()
        .border_color(m.linea)
        .bg(m.panel)
        .child(
            div()
                .w(gpui::relative(0.36))
                .flex()
                .flex_col()
                .justify_center()
                .gap(med(8.))
                .px(med(6.))
                .bg(m.barra)
                .border_r_1()
                .border_color(m.linea)
                .children(lista),
        )
        .child(
            div()
                .flex_1()
                .flex()
                .flex_col()
                .justify_center()
                .gap(med(6.))
                .px(med(8.))
                .child(raya(0.9, m.texto))
                .child(raya(0.65, m.apagado))
                .child(div().w(med(22.)).h(med(10.)).mt(med(2.)).rounded(med(3.)).bg(m.acento)),
        )
}
