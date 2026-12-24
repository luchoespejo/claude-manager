//! Las mismas tarjetas de la lista, en una columna por estado. Soltar una en otra columna pregunta antes de cambiarla en Jira: hasta que
//! Jira no acepta, la tarjeta no se mueve.
use gpui::{
    AnyElement, AppContext, Context, Div, InteractiveElement, IntoElement, MouseButton, MouseDownEvent, ParentElement, Render,
    ScrollHandle, SharedString, StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder,
};

use super::{Tarjeta, panel::Panel, por_estado, urgencia};
use crate::{
    medida::med,
    piezas::punto,
    tema::Tema,
    ventana::{acercar, cartel, icono},
};

const COLUMNA: f32 = 272.;
const COLUMNA_MAX: f32 = 380.;

struct LlevaTarjeta(Tarjeta);
struct LlevaColumna(String);

/// Lo que acompaña al ratón mientras se arrastra.
struct Fantasma(SharedString);
impl Render for Fantasma {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.global::<Tema>();
        div()
            .max_w(med(COLUMNA))
            .px_3()
            .py_2()
            .rounded_md()
            .bg(t.flota)
            .border_1()
            .border_color(t.linea_flota)
            .text_size(med(13.))
            .text_color(t.texto)
            .child(div().truncate().child(self.0.clone()))
    }
}

/// A qué tarjeta se va con una flecha. Las columnas van como `por_estado`.
fn vecina(columnas: &[Vec<usize>], de: Option<usize>, tecla: &str) -> Option<(usize, usize)> {
    let lugar = de.and_then(|i| {
        let c = columnas.iter().position(|c| c.contains(&i))?;
        Some((c, columnas[c].iter().position(|x| *x == i)?))
    });
    let Some((c, f)) = lugar else {
        return (!columnas.is_empty()).then_some((0, 0));
    };
    let (c, f) = match tecla {
        "up" => (c, f.saturating_sub(1)),
        "down" => (c, f + 1),
        "left" => (c.saturating_sub(1), f),
        _ => ((c + 1).min(columnas.len() - 1), f),
    };
    Some((c, f.min(columnas[c].len() - 1)))
}

impl Panel {
    pub(super) fn mover_en_tablero(&mut self, tecla: &str) {
        let columnas = por_estado(&self.datos.issues, &self.costumbre().orden);
        let claves: Vec<String> = columnas.iter().map(|(x, _)| x.status.clone()).collect();
        let columnas: Vec<Vec<usize>> = columnas.into_iter().map(|(_, v)| v).collect();
        if let Some((c, f)) = vecina(&columnas, self.tabla.marcada, tecla) {
            self.tabla.marcada = Some(columnas[c][f]);
            self.rollo_tablero.scroll_to_item(c);
            if let Some(r) = self.rollos.get(&claves[c]) {
                r.scroll_to_item(f);
            }
        }
    }

    /// Cada columna recuerda por dónde iba.
    pub(super) fn poner_rollos(&mut self) {
        for x in &self.datos.issues {
            if !self.rollos.contains_key(&x.status) {
                self.rollos.insert(x.status.clone(), ScrollHandle::new());
            }
        }
    }

    pub(super) fn tablero(&self, cx: &mut Context<Self>) -> Div {
        let columnas = por_estado(&self.datos.issues, &self.costumbre().orden);
        let cuantas = columnas.len();
        let columnas: Vec<AnyElement> = columnas
            .into_iter()
            .enumerate()
            .map(|(c, (x, v))| self.columna(x, &v, c == 0, c + 1 == cuantas, cx))
            .collect();
        let t = cx.global::<Tema>();
        div()
            .flex()
            .flex_col()
            .h_full()
            .children(self.falla_de_jira(t))
            .child(
                div()
                    .id("tablero")
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .gap_3()
                    .p_4()
                    .overflow_x_scroll()
                    .restrict_scroll_to_axis() // la rueda es de las columnas
                    .track_scroll(&self.rollo_tablero)
                    .children(columnas),
            )
            .children(self.faltan(t))
    }

    fn columna(&self, primera: &Tarjeta, v: &[usize], es_primera: bool, es_ultima: bool, cx: &mut Context<Self>) -> AnyElement {
        let estado = primera.status.clone();
        let cartas: Vec<AnyElement> = v.iter().map(|i| self.carta(*i, cx)).collect();
        let t = cx.global::<Tema>();
        let (encima, para_soltar, para_correr, para_menu) = (t.elegido, estado.clone(), estado.clone(), estado.clone());
        let (de_menu, de_llevar) = (estado.clone(), SharedString::from(estado.clone()));
        let cabeza = div()
            .id("cabeza")
            .flex()
            .flex_none()
            .items_center()
            .gap_2()
            .h(med(40.))
            .px_3()
            .cursor_grab()
            .child(punto(primera.tinta(t)))
            .child(div().min_w_0().truncate().child(estado.clone()))
            .child(div().text_color(t.apagado).child(v.len().to_string()))
            .tooltip(cartel(tr!("Arrastrala para cambiarla de lugar")))
            .on_drag(LlevaColumna(estado.clone()), move |_, _, _, cx| {
                cx.new(|_| Fantasma(de_llevar.clone()))
            })
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |p, e: &MouseDownEvent, _, cx| {
                    let (items, donde) = (p.items_estado(&de_menu, es_primera, es_ultima, cx), e.position);
                    let titulo = para_menu.clone();
                    Self::pedir(cx, move |v, window, cx| {
                        v.abrir_menu(titulo.clone(), items.clone(), donde, window, cx)
                    });
                }),
            );
        let lista = div()
            .id("cartas")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap_2()
            .px_2()
            .pb_2()
            .overflow_y_scroll()
            .children(cartas);
        let lista = match self.rollos.get(&estado) {
            Some(r) => lista.track_scroll(r),
            None => lista,
        };
        let no_mueve = estado.clone();
        div()
            .id(SharedString::from(format!("columna-{estado}")))
            .flex()
            .flex_col()
            .flex_grow(1.)
            .flex_shrink_0()
            .flex_basis(med(COLUMNA))
            .min_w(med(COLUMNA)) // si no, la que tiene títulos largos sale más ancha
            .max_w(med(COLUMNA_MAX))
            .h_full()
            .rounded_lg()
            .bg(t.barra)
            .border_1()
            .border_color(t.linea)
            .drag_over::<LlevaTarjeta>(move |d, x, _, _| if x.0.status == no_mueve { d } else { d.bg(encima) })
            .drag_over::<LlevaColumna>(move |d, _, _, _| d.bg(encima))
            .on_drop(cx.listener(move |p, x: &LlevaTarjeta, _, cx| {
                if x.0.status != para_soltar {
                    let (cuenta, x, a) = (p.cual.clone(), x.0.clone(), para_soltar.clone());
                    Self::pedir(cx, move |v, window, cx| v.pasar_tarjeta(&cuenta, &x, Some(&a), window, cx));
                }
            }))
            .on_drop(cx.listener(move |p, x: &LlevaColumna, _, cx| p.llevar(&x.0, &para_correr, cx)))
            .child(cabeza)
            .child(lista)
            .into_any_element()
    }

    fn carta(&self, i: usize, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.global::<Tema>();
        let x = &self.datos.issues[i];
        let abierta = self.abierta.as_ref().is_some_and(|a| a.tarjeta.key == x.key);
        let marcada = self.tabla.marcada == Some(i);
        let (abre, menu, encima) = (x.clone(), x.clone(), t.encima_de(t.panel));
        let nombre = SharedString::from(format!("{} · {}", x.key, x.summary));
        let con_sesion = !self.sesiones(&self.cual, &x.key).is_empty();
        div()
            .id(("carta", i))
            .flex()
            .flex_col()
            .flex_none()
            .gap_2()
            .p_3()
            .rounded_md()
            .bg(t.panel)
            .border_1()
            .border_color(if abierta || marcada { t.acento } else { t.linea })
            .cursor_pointer()
            .hover(move |d| d.bg(encima))
            .child(div().line_clamp(3).child(x.summary.clone()))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_size(med(12.))
                    .text_color(t.apagado)
                    .when(!x.priority.is_empty(), |d| d.child(punto(urgencia(&x.priority, t))))
                    .child(div().flex_none().child(x.key.clone()))
                    .when(con_sesion, |d| {
                        d.child(icono("claude", acercar(t.acento, t)).size(med(12.)).flex_none())
                    })
                    .child(div().flex_1())
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .when(x.assignee.is_empty(), |d| d.text_color(t.tenue))
                            .child(x.quien().to_string()),
                    ),
            )
            .on_drag(LlevaTarjeta(x.clone()), move |_, _, _, cx| cx.new(|_| Fantasma(nombre.clone())))
            .on_click(cx.listener(move |p, _, window, cx| p.abrir(abre.clone(), window, cx)))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |p, e: &MouseDownEvent, _, cx| {
                    let (x, donde, cuenta) = (menu.clone(), e.position, p.cual.clone());
                    Self::pedir(cx, move |v, window, cx| v.menu_tarjeta(&cuenta, &x, donde, window, cx));
                }),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn las_flechas_recorren_las_columnas() {
        let c = vec![vec![4, 1, 7], vec![2]];
        assert_eq!(vecina(&c, None, "down"), Some((0, 0)));
        assert_eq!(vecina(&c, Some(1), "down"), Some((0, 2)));
        assert_eq!(vecina(&c, Some(7), "down"), Some((0, 2)), "abajo de todo se queda");
        assert_eq!(vecina(&c, Some(7), "right"), Some((1, 0)), "la de al lado es más corta");
        assert_eq!(vecina(&c, Some(2), "right"), Some((1, 0)));
        assert_eq!(vecina(&c, Some(4), "up"), Some((0, 0)));
        assert_eq!(vecina(&[], None, "down"), None);
    }
}
