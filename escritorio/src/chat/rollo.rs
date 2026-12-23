//! La barra de desplazamiento de la conversación. Va pegada al borde; el mapa de mensajes queda al lado.
use gpui::{
    Context, InteractiveElement, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, Styled,
    canvas, div, point, px,
};

use super::Chat;
use crate::{medida::med, tema::Tema};

/// Lo que ocupa a la derecha, con el aire que la separa de la agarradera del panel.
pub(super) const ANCHO: f32 = 15.;
const AIRE: f32 = 4.;
const MINIMO: Pixels = px(32.); // con una conversación larga seguiría siendo fácil de agarrar

/// Dónde va la manija y cuánto mide. `alto` es lo que se ve, `tope` lo que se puede correr.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Manija {
    arriba: Pixels,
    mide: Pixels,
    libre: Pixels, // lo que puede bajar
    tope: Pixels,
}

impl Manija {
    fn new(alto: Pixels, tope: Pixels, corrido: Pixels) -> Option<Self> {
        if tope < px(1.) || alto <= MINIMO {
            return None;
        }
        let mide = (alto * (alto / (alto + tope))).max(MINIMO);
        let libre = alto - mide;
        let arriba = libre * (corrido / tope).clamp(0., 1.);
        Some(Self { arriba, mide, libre, tope })
    }

    /// Cuánto hay que correr para que la manija empiece ahí.
    fn corrido(&self, arriba: Pixels) -> Pixels {
        self.tope * (arriba / self.libre).clamp(0., 1.)
    }
}

impl Chat {
    fn manija(&self) -> Option<Manija> {
        let l = &self.lista;
        Manija::new(
            l.viewport_bounds().size.height,
            l.max_offset_for_scrollbar().y,
            -l.scroll_px_offset_for_scrollbar().y,
        )
    }

    fn agarrar(&mut self, y: Pixels, cx: &mut Context<Self>) {
        let Some(m) = self.manija() else { return };
        let y = y - self.lista.viewport_bounds().top();
        // Fuera de la manija, salta hasta ahí y sigue agarrada del medio.
        let adentro = y >= m.arriba && y <= m.arriba + m.mide;
        self.agarre = Some(if adentro { y - m.arriba } else { m.mide / 2. });
        self.lista.scrollbar_drag_started();
        self.llevar(y, cx);
    }

    fn llevar(&mut self, y: Pixels, cx: &mut Context<Self>) {
        let (Some(m), Some(a)) = (self.manija(), self.agarre) else { return };
        self.lista.set_offset_from_scrollbar(point(px(0.), -m.corrido(y - a)));
        cx.notify();
    }

    fn soltar_manija(&mut self, cx: &mut Context<Self>) {
        self.agarre = None;
        self.lista.scrollbar_drag_ended();
        self.seguir_si_termina();
        cx.notify();
    }

    pub(super) fn barra_rollo(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let m = self.manija()?;
        let t = cx.global::<Tema>();
        let (color, fuerte) = (t.apagado.opacity(0.35), t.apagado.opacity(0.7));
        // Agarrada, el mouse la sigue aunque se vaya de la barra.
        let sigue = self.agarre.map(|_| {
            let este = cx.entity();
            canvas(
                |_, _, _| (),
                move |_, _, window, _| {
                    let (mueve, suelta) = (este.clone(), este);
                    window.on_mouse_event(move |e: &MouseMoveEvent, fase, _, cx| {
                        if !fase.capture() {
                            return;
                        }
                        mueve.update(cx, |c, cx| match e.pressed_button {
                            Some(MouseButton::Left) => c.llevar(e.position.y - c.lista.viewport_bounds().top(), cx),
                            _ => c.soltar_manija(cx), // se soltó afuera de la ventana
                        });
                        cx.stop_propagation();
                    });
                    window.on_mouse_event(move |_: &MouseUpEvent, fase, _, cx| {
                        if fase.capture() {
                            suelta.update(cx, |c, cx| c.soltar_manija(cx));
                        }
                    });
                },
            )
            .absolute()
            .size_full()
        });
        Some(
            div()
                .id("rollo")
                .group("rollo")
                .occlude()
                .absolute()
                .top_0()
                .bottom_0()
                .right(med(AIRE))
                .w(med(ANCHO - AIRE))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|c, e: &MouseDownEvent, window, cx| {
                        window.prevent_default(); // no le saca el foco a la caja
                        cx.stop_propagation();
                        c.agarrar(e.position.y, cx);
                    }),
                )
                .children(sigue)
                .child(
                    div()
                        .absolute()
                        .top(m.arriba)
                        .h(m.mide)
                        .right(med(2.))
                        .w(med(6.))
                        .rounded_full()
                        .bg(if self.agarre.is_some() { fuerte } else { color })
                        .group_hover("rollo", move |d| d.bg(fuerte)),
                ),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_manija_va_de_punta_a_punta() {
        let en = |c: f32| Manija::new(px(500.), px(1500.), px(c)).unwrap();
        assert_eq!((en(0.).arriba, en(0.).mide), (px(0.), px(125.)));
        assert_eq!(en(1500.).arriba + en(1500.).mide, px(500.));
        assert_eq!(en(0.).corrido(en(750.).arriba), px(750.));
        assert_eq!((en(0.).corrido(px(-40.)), en(0.).corrido(px(900.))), (px(0.), px(1500.)));
    }

    #[test]
    fn se_puede_agarrar_en_una_conversacion_larga_y_falta_si_entra_todo() {
        assert_eq!(Manija::new(px(500.), px(500_000.), px(0.)).unwrap().mide, MINIMO);
        assert_eq!(Manija::new(px(500.), px(0.), px(0.)), None);
    }
}
