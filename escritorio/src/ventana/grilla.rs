//! Varias sesiones a la vista. Quién está lo decide la persona: si entraran y salieran solas según lo que hace cada una, las terminales
//! cambiarían de tamaño mientras se escribe. Una es siempre la elegida: la cabecera, el panel derecho y la terminal de abajo son de ella.
use super::*;
use crate::{medida::med, menu::Item, piezas::accion};

const TOPE: usize = 9; // más chicas no se leen
const ANCHO_CELDA: f32 = 380.; // unas 45 letras
const ALTO_CELDA: f32 = 170.;

/// Cuántas van por renglón. El último renglón reparte todo el ancho entre las que le tocaron: no quedan huecos.
fn por_renglon(n: usize, ancho: f32) -> usize {
    let ideal = match n {
        0 | 1 => 1,
        2..=4 => 2,
        _ => 3,
    };
    ideal.min((ancho / ANCHO_CELDA) as usize).max(1)
}

impl Acomodo {
    /// Elegir una sesión que no está ocupa el lugar de la que se miraba. Devuelve si cambió algo.
    fn traer(&mut self, id: &str, elegida: Option<&String>) -> bool {
        if !self.grilla || self.celdas.iter().any(|c| c == id) {
            return false;
        }
        match self.celdas.iter_mut().find(|c| Some(&**c) == elegida) {
            Some(c) => *c = id.into(),
            None => self.celdas.push(id.into()),
        }
        true
    }

    /// Con una sola no hay grilla.
    fn depurar(&mut self, existe: impl Fn(&str) -> bool) {
        self.celdas.retain(|c| existe(c));
        self.grilla &= self.celdas.len() > 1;
    }
}

impl Ventana {
    pub(super) fn en_grilla(&self) -> bool {
        self.acomodo.grilla && !self.solo
    }

    /// Las sesiones que se ven ahora: las de la grilla o la elegida.
    pub(super) fn a_la_vista(&self) -> Vec<Sesion> {
        if self.en_grilla() {
            self.acomodo.celdas.iter().filter_map(|id| self.una(id)).collect()
        } else {
            self.sesion().cloned().into_iter().collect()
        }
    }

    /// La ventana recién enfocada le pone su tamaño a todas las que muestra.
    pub(super) fn reclamar(&self, cx: &mut Context<Self>) {
        for s in self.a_la_vista() {
            if let Some(t) = self.abiertas.get(&s.id) {
                t.update(cx, |t, cx| t.reclamar(cx));
            }
        }
    }

    pub(super) fn traer_a_la_grilla(&mut self, id: &str) {
        if self.acomodo.traer(id, self.elegida.as_ref()) {
            self.acomodo.guardar();
        }
    }

    pub(super) fn depurar_grilla(&mut self, e: &Estado) {
        let habia = self.acomodo.celdas.len();
        self.acomodo.depurar(|id| e.sessions.iter().any(|s| s.id == id));
        if self.acomodo.celdas.len() != habia {
            self.acomodo.guardar();
        }
        // Se cerró la elegida, o la ventana recién abre: sigue otra de las que están a la vista.
        if self.acomodo.grilla && self.elegida.is_none() {
            self.elegida = self.acomodo.celdas.first().cloned();
        }
    }

    pub(super) fn alternar_grilla(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.en_sesion() && self.en_grilla() {
            self.acomodo.grilla = false;
            self.acomodo.guardar();
            return self.ver_sesion(window, cx);
        }
        // Vuelve a la que se había armado, si la sesión que se mira es parte de ella.
        let armada = self.acomodo.celdas.len() > 1 && self.elegida.as_ref().is_none_or(|e| self.acomodo.celdas.contains(e));
        if armada {
            self.mostrar_grilla(self.acomodo.celdas.clone(), window, cx);
        } else {
            self.grilla_de_activas(window, cx);
        }
    }

    fn grilla_de_activas(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut ids: Vec<String> = self.pestanas().into_iter().map(|s| s.id.clone()).collect();
        // La elegida entra siempre, aunque haya más que las que caben.
        if let Some(i) = ids.iter().position(|i| Some(i) == self.elegida.as_ref()).filter(|i| *i >= TOPE) {
            ids.swap(i, TOPE - 1);
        }
        ids.truncate(TOPE);
        if ids.len() < 2 {
            return self.decir(
                tr!("Hay una sola sesión en uso. Para ver otra: clic derecho en la lista, «Ver al lado».").into(),
                cx,
            );
        }
        self.mostrar_grilla(ids, window, cx);
    }

    fn mostrar_grilla(&mut self, ids: Vec<String>, window: &mut Window, cx: &mut Context<Self>) {
        let queda = self.elegida.clone().filter(|e| ids.contains(e)).or_else(|| ids.first().cloned());
        (self.acomodo.grilla, self.acomodo.celdas, self.solo) = (true, ids, false);
        self.acomodo.guardar();
        if let Some(id) = queda {
            self.elegir(id, window, cx);
        }
    }

    /// Suma una sesión a lo que se está mirando.
    pub(super) fn al_lado(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let mut ids = if self.acomodo.grilla {
            self.acomodo.celdas.clone()
        } else {
            self.elegida.clone().into_iter().collect()
        };
        if !ids.iter().any(|i| i == id) {
            if ids.len() >= TOPE {
                return self.avisar(
                    trf!(
                        "Entran hasta {TOPE} sesiones: quitá una de la grilla.",
                        "Up to {TOPE} sessions fit: remove one from the grid."
                    ),
                    cx,
                );
            }
            ids.push(id.into());
        }
        if ids.len() > 1 {
            self.mostrar_grilla(ids, window, cx);
        }
        self.elegir(id.into(), window, cx);
    }

    /// Una sesión recién creada: en la grilla se suma, no le saca el lugar a otra.
    pub(super) fn estrenar(&mut self, id: String, window: &mut Window, cx: &mut Context<Self>) {
        if self.acomodo.grilla && self.acomodo.celdas.len() < TOPE {
            self.al_lado(&id, window, cx);
        } else {
            self.elegir(id, window, cx);
        }
    }

    pub(super) fn quitar_de_la_grilla(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(i) = self.acomodo.celdas.iter().position(|c| c == id) else {
            return;
        };
        self.acomodo.celdas.remove(i);
        let vecina = self.acomodo.celdas.get(i.min(self.acomodo.celdas.len().saturating_sub(1))).cloned();
        self.acomodo.grilla = self.acomodo.celdas.len() > 1;
        self.acomodo.guardar();
        match vecina.filter(|_| self.elegida.as_deref() == Some(id)) {
            Some(v) => self.elegir(v, window, cx),
            None => self.volver_al_medio(window, cx),
        }
        cx.notify();
    }

    /// Se soltó una sesión sobre una celda: si ya estaba cambian de lugar, si no se suma.
    fn soltar(&mut self, llega: &str, sobre: &str, window: &mut Window, cx: &mut Context<Self>) {
        let c = &mut self.acomodo.celdas;
        let lugar = |c: &[String], id: &str| c.iter().position(|x| x == id);
        match (lugar(c, llega), lugar(c, sobre)) {
            (Some(a), Some(b)) => {
                c.swap(a, b);
                self.acomodo.guardar();
                cx.notify();
            }
            _ => self.al_lado(llega, window, cx),
        }
    }

    pub(super) fn boton_grilla(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let t = cx.global::<Tema>();
        accion("b-grilla", "grilla", t.apagado, t)
            .when(self.en_sesion() && self.en_grilla(), |d| d.bg(t.elegido))
            .tooltip(cartel(tr!("Varias sesiones a la vista (Ctrl+Shift+G)")))
            .on_click(cx.listener(|v, _, window, cx| v.alternar_grilla(window, cx)))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|v, e: &gpui::MouseDownEvent, window, cx| {
                    let items = vec![
                        Item::new(
                            tr!("Traer las sesiones activas"),
                            |v: &mut Self, window: &mut Window, cx: &mut Context<Self>| v.grilla_de_activas(window, cx),
                        )
                        .icono("grilla"),
                    ];
                    v.abrir_menu(tr!("Varias a la vista").into(), items, e.position, window, cx);
                }),
            )
    }

    pub(super) fn dibujar_grilla(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let sesiones = self.a_la_vista();
        let n = por_renglon(sesiones.len(), self.ancho_medio(window));
        let renglones: Vec<_> = sesiones
            .chunks(n)
            .map(|r| {
                let celdas: Vec<_> = r.iter().map(|s| self.celda(s, cx)).collect();
                div().flex().flex_1().min_h(med(ALTO_CELDA)).gap(med(6.)).children(celdas)
            })
            .collect();
        div()
            .id("grilla")
            .size_full()
            .flex()
            .flex_col()
            .gap(med(6.))
            .p(med(6.))
            .overflow_y_scroll()
            .children(renglones)
            .into_any_element()
    }

    fn celda(&self, s: &Sesion, cx: &mut Context<Self>) -> AnyElement {
        let vista = match self.chats.get(&s.id) {
            Some(c) => Some(AnyView::from(c.clone())),
            None => self.abiertas.get(&s.id).map(|t| AnyView::from(t.clone())),
        };
        let t = cx.global::<Tema>();
        let elegida = self.elegida.as_ref() == Some(&s.id);
        let (acento, titulo) = (t.acento, s.titulo());
        let [toca, arriba_toca, menu, foco, quita, sobre]: [String; 6] = std::array::from_fn(|_| s.id.clone());
        let estado = tinta_estado(s, t).map(|c| (texto_estado(s), c)).filter(|(e, _)| !e.is_empty());
        let rama = s.git.as_ref().map(|g| g.branch.clone()).unwrap_or_default();
        let arriba = div()
            .id("arriba")
            .flex()
            .flex_none()
            .items_center()
            .gap_2()
            .h(med(32.))
            .pl_3()
            .pr_1()
            .border_b_1()
            .border_color(t.linea)
            .when(elegida, |d| d.bg(t.elegido))
            .child(marca(s, t))
            .child(div().flex_none().max_w(gpui::relative(0.5)).truncate().child(titulo.clone()))
            .children(self.cuenta(s, t))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(med(12.))
                    .text_color(t.apagado)
                    .child(rama),
            )
            .children(estado.map(|(e, c)| div().flex_none().text_size(med(12.)).text_color(acercar(c, t)).child(e)))
            .child(
                accion("c-foco", "foco", t.apagado, t)
                    .size(med(24.))
                    .tooltip(cartel(tr!("Solo esta (Ctrl+Shift+F para volver)")))
                    .on_click(cx.listener(move |v, _, window, cx| {
                        cx.stop_propagation();
                        v.elegir(foco.clone(), window, cx);
                        v.solo = true;
                    })),
            )
            .child(
                accion("c-quitar", "menos", t.apagado, t)
                    .size(med(24.))
                    .tooltip(cartel(tr!("Quitar de la grilla: la sesión sigue")))
                    .on_click(cx.listener(move |v, _, window, cx| {
                        cx.stop_propagation();
                        v.quitar_de_la_grilla(&quita, window, cx)
                    })),
            )
            .on_click(cx.listener(move |v, _, window, cx| v.elegir(arriba_toca.clone(), window, cx)))
            .on_drag(Llevada(s.id.clone()), move |_, _, _, cx| {
                let vez = cx.global::<Tapada>().vez;
                let texto = titulo.clone().into();
                cx.new(|_| Cartel { texto, vez })
            })
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |v, e: &gpui::MouseDownEvent, window, cx| v.menu_sesion(&menu, e.position, window, cx)),
            );
        div()
            .id(SharedString::from(format!("c-{}", s.id)))
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .h_full()
            .rounded_md()
            .overflow_hidden()
            .border_1()
            .border_color(if elegida { t.acento } else { t.linea })
            .drag_over::<Llevada>(move |d, _, _, _| d.border_color(acento))
            .on_drop(cx.listener(move |v, l: &Llevada, window, cx| {
                cx.stop_propagation();
                v.soltar(&l.0, &sobre, window, cx)
            }))
            .child(arriba)
            .child(
                div()
                    .id("adentro")
                    .flex_1()
                    .min_h_0()
                    // Antes que la terminal: tocar adentro la elige, y el clic sigue su camino. Los iconos de arriba quedan afuera:
                    // quitar una celda no tiene que cambiar la sesión que se mira.
                    .capture_any_mouse_down(cx.listener(move |v, _, window, cx| {
                        if v.elegida.as_ref() != Some(&toca) {
                            v.elegir(toca.clone(), window, cx);
                        }
                    }))
                    .children(vista),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn con(ids: &[&str]) -> Acomodo {
        Acomodo {
            grilla: true,
            celdas: ids.iter().map(|i| i.to_string()).collect(),
            ..Default::default()
        }
    }

    #[test]
    fn los_renglones_dependen_del_ancho() {
        assert_eq!([1, 2, 4, 5, 9].map(|n| por_renglon(n, 1400.)), [1, 2, 2, 3, 3]);
        assert_eq!([2, 9].map(|n| por_renglon(n, 800.)), [2, 2]);
        assert_eq!(por_renglon(4, 300.), 1);
    }

    #[test]
    fn elegir_otra_ocupa_el_lugar_de_la_que_se_miraba() {
        let mut a = con(&["a", "b"]);
        assert!(!a.traer("a", Some(&"b".into())));
        assert!(a.traer("c", Some(&"b".into())));
        assert_eq!(a.celdas, ["a", "c"]);
    }

    #[test]
    fn con_una_sola_no_hay_grilla() {
        let mut a = con(&["a", "b", "c"]);
        a.depurar(|i| i != "b");
        assert!(a.grilla && a.celdas == ["a", "c"]);
        a.depurar(|i| i == "a");
        assert!(!a.grilla);
    }
}
