//! Cuánto gasta cada cosa: la memoria de las sesiones y los límites de las cuentas. Un botón chico arriba y el detalle al abrirlo.
use std::time::{SystemTime, UNIX_EPOCH};

use super::*;
use crate::{
    api::{Gasto, Limite},
    medida::med,
    piezas::{accion, barra, chico, insignia, nivel, vacia},
};

const PASO: Duration = Duration::from_secs(5);
const HORA: usize = 60; // mediciones guardadas, una por minuto

/// Cuánto subió desde la primera medición guardada, si es para mirarlo: lo que sube y baja al trabajar no cuenta.
fn subio(hist: &[f32], mb: f32) -> Option<(f32, usize)> {
    let primera = *hist.first()?;
    let mas = mb - primera;
    (hist.len() >= 5 && mas >= 300. && mas >= primera * 0.3).then_some((mas, hist.len()))
}

/// La última hora en columnas, de a dos minutos. La escala es la misma para todas las sesiones: así también se comparan entre sí.
fn historia(g: &Gasto, mayor: f32, tope: f32, t: &Tema) -> Div {
    let mut alturas: Vec<f32> = g.hist.rchunks(2).rev().map(|p| p.iter().copied().fold(0., f32::max)).collect();
    alturas.push(g.mb);
    let faltan = (HORA / 2 + 1).saturating_sub(alturas.len());
    let ultima = alturas.len() - 1;
    let columnas = alturas.into_iter().enumerate().map(move |(i, mb)| {
        let c = if pasa(mb, tope) { t.aviso } else { t.acento };
        let alto = (mb / mayor * 24.).clamp(2., 24.);
        div().flex_1().h(med(alto)).bg(c).when(i != ultima, |d| d.opacity(0.45)) // la de ahora se distingue de lo que ya pasó
    });
    let vacias = (0..faltan).map(move |_| div().flex_1().h(med(2.)).bg(t.linea));
    div()
        .flex()
        .flex_none()
        .items_end()
        .gap(gpui::px(1.))
        .w(med(124.))
        .h(med(24.))
        .children(vacias)
        .children(columnas)
}

fn pasa(mb: f32, tope: f32) -> bool {
    tope > 0. && mb >= tope
}

fn ahora() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0., |d| d.as_secs_f64())
}

pub(super) fn memoria(mb: f32) -> String {
    if mb >= 1024. {
        format!("{} GB", crate::idioma::decimal(f64::from(mb) / 1024., 1))
    } else {
        format!("{mb:.0} MB")
    }
}

fn falta(hasta: f64) -> String {
    let min = ((hasta - ahora()) / 60.).round() as i64;
    match min {
        ..=0 => tr!("ya se renovó").into(),
        1..60 => trf!("se renueva en {min} min", "renews in {min} min"),
        60..1440 => trf!("se renueva en {} h {:02} min", "renews in {} h {:02} min", min / 60, min % 60),
        _ => trf!("se renueva en {} d {} h", "renews in {} d {} h", min / 1440, min % 1440 / 60),
    }
}

/// Lo que vale ahora: un límite que ya se renovó está en cero aunque la última lectura diga otra cosa.
fn vigente(l: &Option<Limite>) -> Option<f32> {
    let l = l.as_ref()?;
    Some(if l.renueva().is_some_and(|h| h <= ahora()) { 0. } else { l.pct })
}

/// El servidor mide cuando se le pregunta: cada 20 s con la ventana a la vista y cada 5 con el detalle abierto.
pub(super) fn medir(serv: Servidor, window: &mut Window, cx: &mut Context<Ventana>) -> Task<()> {
    cx.spawn_in(window, async move |this, cx| {
        for vuelta in 0.. {
            let toca = this.update_in(cx, |v, window, _| {
                v.panel == Some(Panel::Recursos) || (vuelta % 4 == 0 && (window.is_window_active() || v.recursos.is_none()))
            });
            match toca {
                Err(_) => return,
                Ok(true) => {
                    let s = serv.clone();
                    let r = cx
                        .background_executor()
                        .spawn(async move { s.leer::<Recursos>("/api/resources") })
                        .await;
                    let poner = |v: &mut Ventana, cx: &mut Context<Ventana>| {
                        if let Ok(r) = r {
                            v.poner_recursos(r, cx);
                        }
                    };
                    if this.update(cx, poner).is_err() {
                        return;
                    }
                }
                Ok(false) => {}
            }
            cx.background_executor().timer(PASO).await;
        }
    })
}

impl Ventana {
    pub(super) fn en_orden(&self) -> Vec<&Cuenta> {
        let mut v: Vec<&Cuenta> = self.cuentas.values().collect();
        v.sort_by(|a, b| a.name.cmp(&b.name));
        v
    }

    /// Avisa cuando una sesión pasa el tope de memoria. Al abrir no avisa de las que ya estaban pasadas.
    fn poner_recursos(&mut self, r: Recursos, cx: &mut Context<Self>) {
        let pasadas = |r: &Recursos| r.sessions.iter().filter(|s| s.high).map(|s| s.id.clone()).collect::<HashSet<_>>();
        if let Some(antes) = self.recursos.as_ref().map(pasadas)
            && let Some(s) = r.sessions.iter().find(|s| s.high && !antes.contains(&s.id))
        {
            let (nombre, cuanto) = (&s.name, memoria(s.mb));
            self.avisar(trf!("{nombre} usa {cuanto} de memoria", "{nombre} is using {cuanto} of memory"), cx);
        }
        self.recursos = Some(r);
        cx.notify();
    }

    /// Avisa cuando una cuenta llega al tope. Compara con la lectura anterior: al abrir no avisa de lo que ya estaba agotado.
    pub(super) fn poner_uso(&mut self, uso: HashMap<String, Uso>, cx: &mut Context<Self>) {
        let lleno = |u: Option<&Uso>| u.is_some_and(|u| [&u.five_hour, &u.seven_day].iter().any(|l| vigente(l) >= Some(100.)));
        let agotada = self
            .en_orden()
            .into_iter()
            .find(|c| self.uso.contains_key(&c.name) && !lleno(self.uso.get(&c.name)) && lleno(uso.get(&c.name)))
            .map(|c| c.nombre().to_string());
        self.uso = uso;
        if let Some(c) = agotada {
            self.avisar(trf!("La cuenta {c} llegó a su límite", "Account {c} reached its limit"), cx);
        }
        cx.notify();
    }

    pub(super) fn abrir_panel(&mut self, p: Panel, window: &mut Window, cx: &mut Context<Self>) {
        self.tapar(window, cx);
        self.panel = Some(p);
        window.focus(&self.foco.clone(), cx);
        cx.notify();
    }

    pub(super) fn botones_consumo(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let t = cx.global::<Tema>();
        let (encima, elegido) = (t.encima, t.elegido);
        let boton = |id: &'static str, abierto: bool| {
            div()
                .id(id)
                .flex()
                .flex_none()
                .items_center()
                .gap_2()
                .h(med(28.))
                .px_2()
                .rounded_md()
                .cursor_pointer()
                .text_size(med(12.))
                .hover(move |d| d.bg(encima))
                .when(abierto, |d| d.bg(elegido))
        };
        let mut v = vec![];
        if let Some(r) = self.recursos.as_ref().filter(|r| r.supported) {
            let c = if r.sessions.iter().any(|s| pasa(s.mb, r.limit_mb)) {
                t.aviso
            } else {
                t.apagado
            };
            v.push(
                boton("b-ram", self.panel == Some(Panel::Recursos))
                    .child(icono("chip", c).size(med(15.)))
                    .child(
                        div()
                            .w(med(48.))
                            .text_color(if c == t.aviso { c } else { t.texto })
                            .child(memoria(r.total_mb)),
                    )
                    .tooltip(cartel(tr!("Memoria y procesador de cada sesión")))
                    .on_click(cx.listener(|v, _, window, cx| v.abrir_panel(Panel::Recursos, window, cx)))
                    .into_any_element(),
            );
        }
        // De cada cuenta, el límite que está más cerca del tope: es el que va a frenar.
        let cuentas = self.en_orden().into_iter().map(|c| {
            let u = self.uso.get(&c.name);
            let peor = u.and_then(|u| {
                [vigente(&u.five_hour), vigente(&u.seven_day)]
                    .into_iter()
                    .flatten()
                    .reduce(f32::max)
            });
            let nombre = c.nombre();
            let tinta = peor.filter(|p| *p >= 70.).map_or(t.texto, |p| acercar(nivel(p, t), t));
            div()
                .flex()
                .items_center()
                .gap_1()
                .child(insignia(nombre, color(&c.color, t.apagado), t))
                .child(
                    div()
                        .w(med(32.))
                        .text_color(tinta)
                        .child(peor.map_or("—".into(), |p| format!("{p:.0}%"))),
                )
        });
        if !self.cuentas.is_empty() {
            v.push(
                boton("b-uso", self.panel == Some(Panel::Consumo))
                    .children(cuentas)
                    .tooltip(cartel(tr!("Consumo de las cuentas: el límite más cerca del tope")))
                    .on_click(cx.listener(|v, _, window, cx| v.abrir_panel(Panel::Consumo, window, cx)))
                    .into_any_element(),
            );
        }
        v
    }

    pub(super) fn desplegado(&self, p: Panel, cx: &mut Context<Self>) -> AnyElement {
        let (titulo, detalle, cuerpo) = match p {
            Panel::Recursos => (
                tr!("Recursos por sesión"),
                tr!("Las columnas son la última hora"),
                self.recursos(cx),
            ),
            Panel::Consumo => (
                tr!("Consumo de las cuentas"),
                tr!("Se actualiza cuando una sesión responde"),
                self.limites(cx),
            ),
            Panel::Apariencia => (tr!("Apariencia"), tr!("Las flechas recorren los temas"), self.apariencia(cx)),
        };
        let t = cx.global::<Tema>();
        div()
            .occlude()
            .absolute()
            .top(med(44.))
            .right(med(8.))
            .w(med(if p == Panel::Recursos { 640. } else { 520. })) // con lugar para cuánto subió cada una
            .max_w(gpui::relative(0.96))
            .max_h(gpui::relative(0.85))
            .flex()
            .flex_col()
            .rounded_xl()
            .bg(t.flota)
            .border_1()
            .border_color(t.linea_flota)
            .shadow_lg()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap_3()
                    .h(med(48.))
                    .pl_5()
                    .pr_3()
                    .border_b_1()
                    .border_color(t.linea)
                    .child(div().text_size(med(15.)).font_weight(FontWeight::SEMIBOLD).child(titulo))
                    .child(div().flex_1().text_size(med(12.)).text_color(t.apagado).child(detalle))
                    .child(
                        accion("p-cerrar", "cerrar", t.apagado, t)
                            .tooltip(cartel(tr!("Cerrar (Esc)")))
                            .on_click(cx.listener(|v, _, window, cx| v.destapar(window, cx))),
                    ),
            )
            .child(
                div()
                    .id("p-cuerpo")
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .overflow_y_scroll()
                    .py_2()
                    .children(cuerpo),
            )
            .into_any_element()
    }

    fn recursos(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let t = cx.global::<Tema>();
        let Some(r) = &self.recursos else {
            return vec![vacia(tr!("Midiendo…"), t)];
        };
        let total = |rotulo: &'static str, mb: f32| {
            div()
                .flex_1()
                .child(div().text_size(med(12.)).text_color(t.apagado).child(rotulo))
                .child(div().text_size(med(17.)).font_weight(FontWeight::SEMIBOLD).child(memoria(mb)))
        };
        let totales = div()
            .flex()
            .flex_none()
            .px_5()
            .pt_1()
            .pb_3()
            .child(total(tr!("Sesiones"), r.total_mb))
            .child(total(tr!("Servidor"), r.manager_mb))
            .child(total(tr!("Libre en la PC"), r.free_mb));
        let mayor = r.sessions.iter().map(|s| s.mb).fold(1., f32::max);
        let mut v = vec![totales.into_any_element()];
        v.extend(r.sessions.iter().map(|g| self.fila_gasto(g, mayor, r.limit_mb, cx)));
        if r.sessions.is_empty() {
            v.push(vacia(tr!("No hay sesiones abiertas"), t));
        }
        let whisper = match r.whisper.loaded {
            true => trf!("cargado, {}", "loaded, {}", memoria(r.whisper.mb)),
            false => tr!("apagado").into(),
        };
        let pie = trf!(
            "Dictado (Whisper): {whisper}. La cantidad de MCP es aproximada.",
            "Dictation (Whisper): {whisper}. The number of MCPs is approximate."
        );
        v.push(
            div()
                .px_5()
                .pt_2()
                .pb_1()
                .text_size(med(12.))
                .text_color(t.apagado)
                .child(pie)
                .into_any_element(),
        );
        v
    }

    fn fila_gasto(&self, g: &Gasto, mayor: f32, tope: f32, cx: &Context<Self>) -> AnyElement {
        let t = cx.global::<Tema>();
        let s = self.estado.sessions.iter().find(|s| s.id == g.id);
        let (id, encima) = (g.id.clone(), t.encima);
        let procesos = if g.procs == 1 {
            tr!("proceso", "process")
        } else {
            tr!("procesos", "processes")
        };
        div()
            .id(SharedString::from(format!("g-{}", g.id)))
            .flex()
            .flex_none()
            .items_center()
            .gap_3()
            .h(med(46.))
            .mx_2()
            .px_3()
            .rounded_md()
            .cursor_pointer()
            .hover(move |d| d.bg(encima))
            .children(s.map(|s| marca(s, t)))
            .child(
                div().flex_1().min_w_0().child(div().truncate().child(g.name.clone())).child(
                    div()
                        .text_size(med(12.))
                        .text_color(t.apagado)
                        .flex()
                        .gap_2()
                        .child(div().flex_none().child(format!("{} {procesos} · {} MCP", g.procs, g.mcp)))
                        .children(subio(&g.hist, g.mb).map(|(mas, min)| {
                            let mas = memoria(mas);
                            div()
                                .truncate()
                                .text_color(acercar(t.aviso, t))
                                .child(trf!("subió {mas} en {min} min", "up {mas} in {min} min"))
                        })),
                ),
            )
            .child(historia(g, mayor, tope, t))
            .child(div().w(med(60.)).flex_none().text_right().child(memoria(g.mb)))
            .child(
                div()
                    .w(med(64.))
                    .flex_none()
                    .text_right()
                    .text_size(med(12.))
                    .text_color(t.apagado)
                    .child(format!("{:.0}% CPU", g.cpu)),
            )
            .on_click(cx.listener(move |v, _, window, cx| {
                v.destapar(window, cx);
                v.elegir(id.clone(), window, cx);
            }))
            .into_any_element()
    }

    fn limites(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let t = cx.global::<Tema>();
        let medidor = |rotulo: &'static str, l: &Option<Limite>| {
            let pct = vigente(l);
            let cuando = l.as_ref().and_then(|l| l.renueva()).map(falta).unwrap_or_default();
            div()
                .flex()
                .items_center()
                .gap_3()
                .h(med(26.))
                .child(div().w(med(56.)).flex_none().text_color(t.apagado).child(rotulo))
                .child(barra(pct.unwrap_or(0.), nivel(pct.unwrap_or(0.), t), t).flex_1())
                .child(
                    div()
                        .w(med(38.))
                        .flex_none()
                        .text_right()
                        .child(pct.map_or("—".into(), |p| format!("{p:.0}%"))),
                )
                .child(
                    div()
                        .w(med(170.))
                        .flex_none()
                        .text_size(med(12.))
                        .text_color(t.apagado)
                        .child(cuando),
                )
        };
        let administrar =
            div()
                .flex()
                .flex_none()
                .px_5()
                .pt_2()
                .pb_1()
                .child(
                    chico("u-cuentas", tr!("Administrar las cuentas…"), t).on_click(cx.listener(|v, _, window, cx| {
                        v.destapar(window, cx);
                        v.ver_ajustes_en(ajustes::Seccion::Claude, window, cx);
                    })),
                );
        let nada = Uso::default();
        self.en_orden()
            .into_iter()
            .map(|c| {
                let u = self.uso.get(&c.name).unwrap_or(&nada);
                let etiqueta = c.nombre();
                let abiertas = self.abiertas_de(&c.name);
                let hace = ((ahora() - u.at) / 60.) as i64;
                let cuando = match (u.at, hace) {
                    (0., _) => tr!("sin datos hasta que una sesión responda").into(),
                    (_, ..10) => tr!("en vivo").into(),
                    (_, 10..120) => trf!("dato de hace {hace} min", "data from {hace} min ago"),
                    _ => trf!("dato de hace {} h", "data from {} h ago", hace / 60),
                };
                let nombre_cuenta = c.name.clone();
                div()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .px_5()
                    .py_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .h(med(32.))
                            .child(insignia(etiqueta, color(&c.color, t.apagado), t))
                            .child(div().font_weight(FontWeight::SEMIBOLD).child(etiqueta.to_string()))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(med(12.))
                                    .text_color(t.apagado)
                                    .child(format!("{} · {cuando}", cuantas_abiertas(abiertas))),
                            )
                            .child(
                                accion(SharedString::from(format!("u-{}", c.name)), "mas", t.apagado, t)
                                    .tooltip(cartel(tr!("Nueva sesión con esta cuenta")))
                                    .on_click(cx.listener(move |v, _, window, cx| v.nueva_con(&nombre_cuenta, window, cx))),
                            ),
                    )
                    .child(medidor(tr!("5 horas", "5 hours"), &u.five_hour))
                    .child(medidor(tr!("Semana"), &u.seven_day))
                    .into_any_element()
            })
            .chain([administrar.into_any_element()])
            .collect()
    }

    pub(super) fn abiertas_de(&self, cuenta: &str) -> usize {
        self.estado.sessions.iter().filter(|s| s.profile == cuenta && s.alive).count()
    }

    pub(super) fn nueva_con(&mut self, cuenta: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.destapar(window, cx);
        self.abrir_nueva(None, window, cx);
        self.en_nueva(cx, |n, cx| n.con_cuenta(cuenta, cx));
    }
}

pub(super) fn cuantas_abiertas(n: usize) -> String {
    match n {
        1 => tr!("1 sesión abierta").into(),
        n => trf!("{n} sesiones abiertas", "{n} open sessions"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solo_se_cuenta_lo_que_crece_de_verdad() {
        assert_eq!(subio(&[200.; 10], 900.), Some((700., 10)));
        assert_eq!(subio(&[200.; 10], 450.), None, "poco");
        assert_eq!(subio(&[4000.; 10], 4400.), None, "poco para lo que ya usaba");
        assert_eq!(subio(&[200.; 2], 900.), None, "recién abierta: arrancar no es crecer");
        assert_eq!(subio(&[], 900.), None);
    }

    #[test]
    fn sin_tope_no_se_marca_nada() {
        assert!(pasa(3000., 2560.));
        assert!(!pasa(3000., 0.));
    }
}
