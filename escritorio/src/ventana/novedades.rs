//! Lo que pasó en las sesiones que no se están mirando: una terminó, falló o necesita a la persona. Va arriba y no abajo, donde taparía
//! lo que se escribe.
use super::*;
use crate::{
    medida::{self, med},
    piezas::accion,
};

const A_LA_VISTA: usize = 3;
const DURA: Duration = Duration::from_secs(8);

pub(super) struct Novedad {
    id: String,
    estado: String,
    n: usize,
}

/// Qué tan urgente es. Lo que no está acá no se avisa.
fn urgencia(estado: &str) -> Option<usize> {
    ["attention", "error", "done"].iter().position(|e| *e == estado)
}

fn querido(estado: &str, a: &crate::api::Alertas) -> bool {
    match estado {
        "done" => a.on_done,
        "attention" => a.on_attention,
        "error" => a.on_error,
        _ => false,
    }
}

/// Las que esperan algo de la persona: primero lo urgente y, dentro de eso, la que hace más que espera.
fn en_espera(sesiones: &[Sesion]) -> Vec<&Sesion> {
    let mut v: Vec<_> = sesiones.iter().filter(|s| urgencia(&s.state).is_some()).collect();
    v.sort_by_key(|s| (urgencia(&s.state), s.active_at));
    v
}

/// Desde la que se mira se sigue con la próxima, así repetir el atajo las recorre todas.
fn siguiente<'a>(espera: &[&'a Sesion], actual: Option<&String>) -> Option<&'a Sesion> {
    let i = espera.iter().position(|s| Some(&s.id) == actual).map_or(0, |i| i + 1);
    espera.get(i).or(espera.first()).copied().filter(|s| Some(&s.id) != actual)
}

fn tarjeta(x: &Novedad, s: &Sesion, con_atajo: bool, cx: &Context<Ventana>) -> impl IntoElement + use<> {
    let t = cx.global::<Tema>();
    let encima = t.encima_de(t.flota);
    let (id, n) = (x.id.clone(), x.n);
    // Va escrito en la que abre el atajo: un cartelito taparía lo que dice el aviso.
    let atajo = con_atajo.then(|| {
        let d = div().flex_none().text_size(med(11.)).text_color(t.apagado);
        d.child("Ctrl+Shift+A")
    });
    let tinta = tinta_estado(s, t).unwrap_or(t.apagado);
    let mut que = texto_estado(s).to_string();
    if x.estado != "done" && !s.detail.is_empty() {
        que = format!("{que} · {}", s.detail);
    }
    div()
        .id(("novedad", n))
        .occlude()
        .flex()
        .items_center()
        .gap_3()
        .w(med(340.))
        .pl_3()
        .pr_2()
        .py_2()
        .rounded_lg()
        .bg(t.flota)
        .border_1()
        .border_color(t.linea_flota)
        .shadow_lg()
        .cursor_pointer()
        .hover(move |d| d.bg(encima))
        .child(icono(forma(s), tinta).size(med(17.)))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(s.titulo()),
                        )
                        .children(atajo),
                )
                .child(div().truncate().text_size(med(12.)).text_color(acercar(tinta, t)).child(que)),
        )
        .child(
            accion(("novedad-no", n), "cerrar", t.apagado, t)
                .size(med(24.))
                .tooltip(cartel(tr!("Ocultar el aviso")))
                .on_click(cx.listener(move |v, _, _, cx| {
                    cx.stop_propagation();
                    v.novedades.retain(|x| x.n != n);
                    cx.notify();
                })),
        )
        .on_click(cx.listener(move |v, _, window, cx| v.elegir(id.clone(), window, cx)))
}

impl Ventana {
    fn se_esta_viendo(&self, id: &str) -> bool {
        self.en_sesion() && self.a_la_vista().iter().any(|s| s.id == id)
    }

    /// Compara con lo que había: una sesión que ya estaba terminada al abrir la ventana no es novedad.
    pub(super) fn mirar_novedades(&mut self, antes: &[Sesion], cx: &mut Context<Self>) {
        let nuevas: Vec<_> = self
            .estado
            .sessions
            .iter()
            .filter(|s| antes.iter().any(|a| a.id == s.id && a.state != s.state))
            .filter(|s| querido(&s.state, &self.ajustes.alerts) && !self.se_esta_viendo(&s.id))
            .map(|s| (s.id.clone(), s.state.clone()))
            .collect();
        for (id, estado) in nuevas {
            self.novedades.retain(|x| x.id != id);
            self.avisos += 1;
            let n = self.avisos;
            if estado == "done" {
                self.vencer(n, cx);
            }
            self.novedades.push(Novedad { id, estado, n });
        }
        self.depurar_novedades();
    }

    /// Lo que terminó se va solo, pero el tiempo corre con la ventana enfocada: si no, se perdería sin que nadie lo vea.
    fn vencer(&self, n: usize, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(DURA).await;
                let sigue = this.update(cx, |v, cx| {
                    if v.enfocada {
                        v.novedades.retain(|x| x.n != n);
                        cx.notify();
                    }
                    v.novedades.iter().any(|x| x.n == n)
                });
                if !sigue.unwrap_or(false) {
                    return;
                }
            }
        })
        .detach();
    }

    /// Se van las que ya se atendieron, acá o desde el celular.
    pub(super) fn depurar_novedades(&mut self) {
        let mut v = std::mem::take(&mut self.novedades);
        v.retain(|x| self.una(&x.id).is_some_and(|s| s.state == x.estado) && !self.se_esta_viendo(&x.id));
        self.novedades = v;
    }

    pub(super) fn ir_a_la_que_espera(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let actual = self.elegida.as_ref().filter(|_| self.en_sesion());
        match siguiente(&en_espera(&self.estado.sessions), actual).map(|s| s.id.clone()) {
            Some(id) => self.elegir(id, window, cx),
            None => self.decir(tr!("Ninguna otra sesión te espera.").into(), cx),
        }
    }

    pub(super) fn dibujar_novedades(&self, window: &Window, cx: &mut Context<Self>) -> Option<Div> {
        if self.novedades.is_empty() {
            return None;
        }
        let t = cx.global::<Tema>();
        let mut orden: Vec<_> = self.novedades.iter().filter_map(|x| Some((x, self.una(&x.id)?))).collect();
        orden.sort_by_key(|(x, _)| (urgencia(&x.estado), std::cmp::Reverse(x.n)));
        let sobran = orden.len().saturating_sub(A_LA_VISTA);
        let actual = self.elegida.as_ref().filter(|_| self.en_sesion());
        let proxima = siguiente(&en_espera(&self.estado.sessions), actual).map(|s| s.id.clone());
        let tarjetas = orden
            .into_iter()
            .take(A_LA_VISTA)
            .map(|(x, s)| tarjeta(x, &s, proxima.as_ref() == Some(&x.id), cx));
        let mas = (sobran > 0).then(|| {
            let texto = if sobran == 1 {
                tr!("y 1 más").to_string()
            } else {
                trf!("y {sobran} más", "and {sobran} more")
            };
            div()
                .px_3()
                .py_1()
                .rounded_md()
                .bg(t.flota)
                .border_1()
                .border_color(t.linea_flota)
                .text_size(med(12.))
                .text_color(t.apagado)
                .child(texto)
        });
        // Al lado del panel derecho y debajo de las cabeceras, para no tapar sus botones.
        let lista = if self.acomodo.oculto || self.solo { 0. } else { self.acomodo.ancho };
        let derecha = medida::ventana(window).width - lista - self.ancho_medio(window);
        let arriba = match (self.solo, self.en_grilla() && self.en_sesion()) {
            (true, _) => 54.,
            (_, true) => 132.,
            _ => 96.,
        };
        Some(
            div()
                .absolute()
                .top(med(arriba))
                .right(med(derecha + 14.))
                .flex()
                .flex_col()
                .items_end()
                .gap_2()
                .children(tarjetas)
                .children(mas),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(id: &str, estado: &str, hace: i64) -> Sesion {
        serde_json::from_value(json!({"id": id, "state": estado, "activeAt": hace, "active_at": hace})).unwrap()
    }

    #[test]
    fn primero_la_que_necesita_algo_y_la_que_mas_espera() {
        let v = [
            s("a", "done", 1),
            s("b", "attention", 9),
            s("c", "working", 0),
            s("d", "attention", 5),
        ];
        let ids: Vec<_> = en_espera(&v).iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, ["d", "b", "a"]);
    }

    #[test]
    fn repetir_el_atajo_las_recorre_y_vuelve() {
        let v = [s("a", "attention", 1), s("b", "attention", 2), s("c", "done", 3)];
        let e = en_espera(&v);
        let va = |de: Option<&str>| siguiente(&e, de.map(String::from).as_ref()).map(|s| s.id.clone());
        assert_eq!(va(None).as_deref(), Some("a"));
        assert_eq!(va(Some("otra")).as_deref(), Some("a"));
        assert_eq!(va(Some("a")).as_deref(), Some("b"));
        assert_eq!(va(Some("c")).as_deref(), Some("a"));
        assert!(siguiente(&e[..1], Some(&"a".into())).is_none());
    }
}
