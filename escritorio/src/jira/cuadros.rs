//! El sprint a la vista: cómo está, a qué ritmo se cierra y cómo se reparte.
use gpui::{
    AnyElement, Bounds, ClickEvent, Context, Div, FontWeight, Hsla, InteractiveElement, IntoElement, ParentElement, PathBuilder, Pixels,
    SharedString, StatefulInteractiveElement, Styled, Task, Window, canvas, div, point, prelude::FluentBuilder, px, relative,
};

use super::{
    Tarjeta,
    panel::Panel,
    sprint::{Cuantas, Parte, Sprint, decimal, dias, pct},
};
use crate::{
    fecha,
    medida::{med, zoom},
    menu::Item,
    piezas::{barra, desplegable, estado, falla, icono_aviso, pestana, tilde},
    tabla,
    tema::{Tema, tinta_sobre},
    ventana::cartel,
};

const FRESCO: i64 = 60; // segundos: lo mismo que lo guarda el servidor
const ANCHO: f32 = 860.; // con menos, los cuadros van uno abajo del otro
const ALTO: f32 = 240.; // de los gráficos
const HUECO: f32 = 2.; // entre partes que se tocan
const MIRADAS: [(&str, &str); 3] = [("panorama", "Panorama"), ("ritmo", "Ritmo"), ("equipo", "Equipo")];

/// Los sprints abiertos de la cuenta que se mira.
#[derive(Default)]
pub struct Sprints {
    de: (String, bool), // de qué cuenta, y si cuentan las subtareas
    lista: Vec<Sprint>,
    error: String,
    leido: i64,
    carga: Option<Task<()>>,
}

impl Sprints {
    pub fn cuando(&self) -> (bool, i64) {
        (self.carga.is_some(), self.leido)
    }
}

impl Panel {
    pub(super) fn cargar_sprint(&mut self, de_nuevo: bool, cx: &mut Context<Self>) {
        let subtareas = !self.costumbre().sin_subtareas;
        let de = (self.cual.clone(), subtareas);
        if self.sprints.de != de {
            // Con o sin subtareas es el mismo sprint: se sigue viendo hasta que llegue lo otro.
            let lista = if self.sprints.de.0 == de.0 {
                std::mem::take(&mut self.sprints.lista)
            } else {
                vec![]
            };
            self.sprints = Sprints {
                de,
                lista,
                ..Default::default()
            };
        } else if !de_nuevo && (self.sprints.carga.is_some() || fecha::ahora() - self.sprints.leido < FRESCO) {
            return;
        }
        let (s, ruta) = (self.serv.clone(), format!("/api/jira/accounts/{}/sprints", self.cual));
        let t = cx.background_executor().spawn(async move {
            let mut q = vec![("subtasks", if subtareas { "1" } else { "0" })];
            if de_nuevo {
                q.push(("refresh", "1"));
            }
            s.leer_con::<Option<Vec<Sprint>>>(&ruta, &q)
        });
        self.sprints.carga = Some(cx.spawn(async move |this, cx| {
            let r = t.await;
            this.update(cx, |p, cx| {
                p.sprints.carga = None;
                match r {
                    Ok(v) => {
                        p.sprints.lista = v.unwrap_or_default();
                        p.sprints.leido = fecha::ahora();
                        p.sprints.error.clear();
                    }
                    Err(e) => p.sprints.error = format!("{e:#}"),
                }
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    fn el_sprint(&self) -> Option<&Sprint> {
        let cual = self.costumbre().cual_sprint;
        let v = &self.sprints.lista;
        v.iter().find(|s| s.sprint.id == cual).or(v.first())
    }

    pub(super) fn filtros_sprint(&self, cx: &mut Context<Self>) -> Div {
        let t = cx.global::<Tema>();
        let c = self.costumbre();
        let cada = MIRADAS.iter().map(|(id, texto)| {
            pestana(tr!(texto), c.mirada() == *id, t)
                .flex_none()
                .on_click(cx.listener(|p, _, _, cx| p.acomodar(|c| c.mirada = (*id).into(), cx)))
        });
        let subtareas = div()
            .id("jira-subtareas")
            .flex()
            .flex_none()
            .items_center()
            .gap_2()
            .text_color(t.apagado)
            .cursor_pointer()
            .child(tilde(!c.sin_subtareas, t))
            .child(tr!("Contar subtareas"))
            .tooltip(cartel(tr!("Jira las cuenta como actividades: así coinciden los números")))
            .on_click(cx.listener(|p, _, _, cx| {
                p.acomodar(|c| c.sin_subtareas = !c.sin_subtareas, cx);
                p.cargar_sprint(false, cx);
            }));
        let varios = (self.sprints.lista.len() > 1).then(|| {
            let nombre = self.el_sprint().map_or(String::new(), |s| s.sprint.name.clone());
            desplegable("jira-cual-sprint", "", nombre, t).on_click(cx.listener(|p, e: &ClickEvent, _, cx| {
                let (este, donde, cual) = (cx.weak_entity(), e.position(), p.el_sprint().map(|s| s.sprint.id));
                let cada = p.sprints.lista.iter().map(|s| {
                    let (este, id) = (este.clone(), s.sprint.id);
                    Item::new(s.sprint.name.clone(), move |_, _, cx| {
                        este.update(cx, |p, cx| p.acomodar(|c| c.cual_sprint = id, cx)).ok();
                    })
                    .marcado(cual == Some(id))
                });
                let items: Vec<Item> = cada.collect();
                Self::pedir(cx, move |v, window, cx| {
                    v.abrir_menu(tr!("Qué sprint se ve").into(), items.clone(), donde, window, cx)
                });
            }))
        });
        tabla::barra(t)
            .child(div().flex().h_full().gap_5().children(cada))
            .child(div().flex_1())
            .child(subtareas)
            .children(varios)
    }

    pub(super) fn sprint(&self, ancho: f32, cx: &mut Context<Self>) -> Div {
        let t = cx.global::<Tema>();
        let d = &self.sprints;
        let error = (!d.error.is_empty()).then(|| falla(trf!("No se pudo leer el sprint: {}", "Couldn't read the sprint: {}", d.error), t));
        let caja = div().flex().flex_col().h_full().children(error);
        let nada = |texto: &'static str| div().px_5().py_4().text_color(t.apagado).child(texto);
        let Some(s) = self.el_sprint() else {
            return caja.child(match (d.carga.is_some(), d.leido) {
                (true, _) => nada(tr!("Leyendo el sprint…")),
                (_, 0) => nada(tr!("Todavía no se pudo traer nada.")),
                _ => nada(tr!(
                    "No hay un sprint activo en esta cuenta. Cuando se inicie uno en Jira, aparece acá."
                )),
            });
        };
        let util = ancho - 40.;
        let cuerpo = match self.costumbre().mirada() {
            "ritmo" => ritmo(s, util, t),
            "equipo" => equipo(s, util, t),
            _ => self.panorama(s, util, cx),
        };
        let t = cx.global::<Tema>();
        caja.child(
            div()
                .id("sprint")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .child(div().flex().flex_col().gap_4().px_5().py_4().child(titulo(s, t)).child(cuerpo)),
        )
    }

    fn panorama(&self, s: &Sprint, ancho: f32, cx: &mut Context<Self>) -> Div {
        let t = cx.global::<Tema>();
        let (semana, antes) = (s.closed_week, s.closed_before);
        let contra = match semana.cmp(&antes) {
            std::cmp::Ordering::Greater => trf!("{} más que la semana anterior", "{} more than the previous week", semana - antes),
            std::cmp::Ordering::Less => trf!("{} menos que la semana anterior", "{} fewer than the previous week", antes - semana),
            _ => tr!("Igual que la semana anterior").into(),
        };
        let mut n = vec![
            numero(tr!("Por hacer"), s.focus.todo.to_string(), tr!("En la mano del equipo"), t),
            numero(tr!("En curso"), s.focus.doing.to_string(), tr!("En la mano del equipo"), t),
            numero(tr!("Cerradas esta semana"), semana.to_string(), contra, t),
            numero(
                tr!("Sin asignar"),
                s.unassigned.to_string(),
                if s.unassigned > 0 {
                    tr!("Por hacer o en curso, sin dueño")
                } else {
                    tr!("Todo lo que se trabaja tiene dueño")
                },
                t,
            ),
        ];
        if s.points.rated > 0 {
            let (hechos, todos) = (decimal(s.points.done), decimal(s.points.total));
            let nota = trf!("{} de {} tarjetas estimadas", "{} of {} issues estimated", s.points.rated, s.total);
            n.push(numero(tr!("Puntos"), trf!("{hechos} de {todos}", "{hechos} of {todos}"), nota, t));
        }
        let dos = ancho >= ANCHO;
        let objetivo = (!s.sprint.goal.is_empty()).then(|| cuadro(tr!("Objetivo del sprint"), t).child(s.sprint.goal.clone()));
        columna()
            .child(numeros(n, ancho))
            .child(al_lado(
                vec![contra_tiempo(s, t), reparto(s, if dos { ancho / 2. - 60. } else { ancho - 40. }, t)],
                dos,
            ))
            .children(objetivo)
            .child(self.para_mirar(s, cx))
    }

    /// Lo parado y lo que no tiene dueño.
    fn para_mirar(&self, s: &Sprint, cx: &Context<Self>) -> Div {
        let t = cx.global::<Tema>();
        cuadro(tr!("Para mirar"), t)
            .when(s.watch.is_empty(), |d| d.child(nota(tr!("Nada parado ni sin dueño."), t)))
            .child(div().flex().flex_col().children(s.watch.iter().enumerate().map(|(i, x)| {
                let encima = t.encima;
                let motivo = if x.reason == "stalled" {
                    trf!("{} hace {}", "{} for {}", x.status, dias(x.days))
                } else {
                    tr!("Sin asignar").into()
                };
                let abre = Tarjeta {
                    key: x.key.clone(),
                    summary: x.summary.clone(),
                    url: x.url.clone(),
                    ..Default::default()
                };
                div()
                    .id(("mirar", i))
                    .flex()
                    .items_center()
                    .gap_3()
                    .min_h(med(40.))
                    .mx(med(-8.))
                    .px_2()
                    .rounded_md()
                    .cursor_pointer()
                    .hover(move |d| d.bg(encima))
                    .child(div().flex_none().w(med(76.)).text_color(t.apagado).child(x.key.clone()))
                    .child(div().flex_1().min_w_0().truncate().child(x.summary.clone()))
                    .child(estado(motivo, t.aviso, t).flex_none())
                    .on_click(cx.listener(move |p, _, window, cx| p.abrir_clave(abre.clone(), window, cx)))
            })))
    }
}

fn contra_tiempo(s: &Sprint, t: &Tema) -> Div {
    let (frase, mal) = s.como_va();
    let hecho = pct(s.counts.done, s.total);
    cuadro(tr!("Tiempo contra trabajo"), t)
        .children(s.tiempo().map(|x| {
            let valor = if x.vencido > 0 {
                tr!("Plazo cumplido").to_string()
            } else {
                trf!("{} de {} · {} %", "{} of {} · {}%", x.pasaron, dias(x.largo), x.pct)
            };
            medidor(tr!("Tiempo transcurrido"), valor, x.pct, t.apagado, t)
        }))
        .child(medidor(
            tr!("Trabajo cerrado"),
            trf!("{} de {} · {hecho} %", "{} of {} · {hecho}%", s.counts.done, s.total),
            hecho,
            t.bien,
            t,
        ))
        .child(
            div()
                .flex()
                .items_start()
                .gap_2()
                .pt_1()
                .children(mal.then(|| icono_aviso(t)))
                .child(div().flex_1().min_w_0().child(frase)),
        )
}

/// En qué estado están las tarjetas. `ancho` es el de la barra.
fn reparto(s: &Sprint, ancho: f32, t: &Tema) -> Div {
    let partes = [
        (tr!("Hecho"), s.counts.done, t.bien),
        (tr!("Esperan a otros"), s.focus.waiting, t.aviso),
        (tr!("En curso"), s.focus.doing, t.acento),
        (tr!("Por hacer"), s.focus.todo, t.apagado),
    ];
    let espera: Vec<String> = s.focus.waiting_by.iter().map(|x| format!("{} {}", x.name, x.count)).collect();
    let canceladas = s.counts.cancelled;
    cuadro(trf!("Estado de las {} tarjetas", "Status of the {} issues", s.total), t)
        .child(partida("reparto", &partes, ancho, 28., t))
        .child(leyenda(
            partes
                .iter()
                .filter(|p| p.1 > 0)
                .map(|p| (trf!("{} {} %", "{} {}%", p.0, pct(p.1, s.total)), p.2)),
            t,
        ))
        .when(!espera.is_empty(), |d| {
            d.child(nota(trf!("Esperan a otros: {}.", "Waiting on others: {}.", espera.join(", ")), t))
        })
        .when(canceladas > 0, |d| {
            d.child(nota(
                trf!("Canceladas, que no cuentan: {canceladas}.", "Canceled, not counted: {canceladas}."),
                t,
            ))
        })
}

// -------------------------------------------------------------------- ritmo y equipo

fn ritmo(s: &Sprint, ancho: f32, t: &Tema) -> Div {
    let (Some(r), Some(x)) = (s.ritmo(), s.tiempo()) else {
        return columna().child(nota(tr!("Sin fechas de inicio y fin no se puede dibujar el ritmo."), t));
    };
    let quedan = s.sin_cerrar();
    let necesario = match r.necesario {
        Some(n) => numero(
            tr!("Ritmo necesario"),
            trf!("{} por día", "{} per day", decimal(n)),
            trf!("{quedan} en {}", "{quedan} in {}", dias(x.quedan)),
            t,
        ),
        None => numero(tr!("Ritmo necesario"), "—".into(), tr!("El plazo ya pasó"), t),
    };
    let al_final = if x.vencido > 0 {
        numero(tr!("Quedan"), quedan.to_string(), tr!("Pasado el plazo"), t)
    } else {
        let cuando = trf!(
            "Sin cerrar el {}, si nada cambia",
            "Open on {}, if nothing changes",
            s.fecha(s.sprint.end)
        );
        numero(tr!("A este ritmo"), format!("~{}", r.al_final), cuando, t)
    };
    let n = vec![
        numero(tr!("Sin cerrar"), quedan.to_string(), trf!("de {}", "of {}", s.total), t),
        numero(
            tr!("Ritmo hasta hoy"),
            trf!("{} por día", "{} per day", decimal(r.por_dia)),
            trf!("{} en {}", "{} in {}", cierres(s.counts.done), dias(r.hoy as i64)),
            t,
        ),
        necesario,
        al_final,
    ];
    let quema = cuadro(tr!("Tarjetas sin cerrar, día por día"), t)
        .child(quema(s, t))
        .child(leyenda(
            [
                Some((tr!("Real").to_string(), t.acento)),
                Some(("Ideal".to_string(), t.apagado)),
                (x.vencido == 0).then(|| (tr!("Proyección al ritmo actual").to_string(), t.aviso)),
            ]
            .into_iter()
            .flatten(),
            t,
        ))
        .child(nota(
            tr!("Sale de la fecha en que se cerró cada tarjeta. No ve las que se sumaron o se sacaron a mitad del sprint."),
            t,
        ));
    let cerradas = cuadro(tr!("Cerradas por día"), t).child(cerradas(s, r.por_dia, t)).child(nota(
        trf!(
            "La línea es el promedio: {} por día.",
            "The line is the average: {} per day.",
            decimal(r.por_dia)
        ),
        t,
    ));
    columna().child(numeros(n, ancho)).child(if ancho >= ANCHO {
        // El gráfico principal lleva más lugar.
        div()
            .flex()
            .gap_4()
            .child(quema.flex_grow(1.).flex_basis(relative(0.6)).min_w_0())
            .child(cerradas.flex_grow(1.).flex_basis(relative(0.35)).min_w_0())
    } else {
        columna().child(quema).child(cerradas)
    })
}

/// Lo que falta cerrar, contra lo ideal y contra lo que da el ritmo de hoy. Cada día es una franja con su punto en el medio.
fn quema(s: &Sprint, t: &Tema) -> Div {
    let (Some(r), Some(x)) = (s.ritmo(), s.tiempo()) else {
        return div();
    };
    let franjas = (x.largo as usize).max(r.hoy) + 1;
    let paso = s.total.div_ceil(4).max(1);
    let techo = (paso * 4) as f32;
    let en_x = move |i: usize| (i as f32 + 0.5) / franjas as f32;
    let en_y = move |n: f32| 1. - n / techo;
    let hoy = (en_x(r.hoy), en_y(s.days[r.hoy].remaining as f32));
    let real: Vec<(f32, f32)> = s
        .days
        .iter()
        .enumerate()
        .map(|(i, d)| (en_x(i), en_y(d.remaining as f32)))
        .collect();
    let ideal = [(en_x(0), en_y(s.total as f32)), (en_x(x.largo as usize), 1.)];
    let sigue = (x.vencido == 0 && r.hoy + 1 < franjas).then(|| [hoy, (en_x(franjas - 1), en_y(r.al_final as f32))]);
    let (linea, apagado, acento, aviso, fondo) = (t.linea, t.apagado, t.acento, t.aviso, t.barra);
    let dibujo = canvas(
        |_, _, _| (),
        move |b, _, window, _| {
            for k in 0..=4 {
                let y = k as f32 / 4.;
                trazo(&[(0., y), (1., y)], 1., false, linea, b, window);
            }
            trazo(&ideal, 1.5, true, apagado, b, window);
            trazo(&[(hoy.0, 0.), (hoy.0, 1.)], 1., false, apagado, b, window);
            if let Some(v) = sigue {
                trazo(&v, 2., true, aviso, b, window);
                redondel(v[1], aviso, fondo, b, window);
            }
            trazo(&real, 2., false, acento, b, window);
            redondel(hoy, acento, fondo, b, window);
        },
    );
    let dias = (0..franjas).map(|i| {
        let d = div().id(("dia", i)).flex_1().h_full();
        match s.days.get(i) {
            Some(x) => {
                let encima = t.encima;
                d.hover(move |d| d.bg(encima)).tooltip(cartel(trf!(
                    "{}: {} sin cerrar, {} ese día",
                    "{}: {} open, {} that day",
                    s.fecha(x.day),
                    x.remaining,
                    cierres(x.closed)
                )))
            }
            None => d,
        }
    });
    let cada = franjas.div_ceil(7);
    let de_que_dia = |i: usize| s.fecha(s.sprint.start + i as i64 * 86_400_000);
    let abajo = (0..franjas).map(|i| {
        let texto = if i % cada == 0 { de_que_dia(i) } else { String::new() };
        centrado(texto)
    });
    let rotulo = |texto: String| div().absolute().text_size(med(12.)).whitespace_nowrap().child(texto);
    let arriba = |y: f32| relative(y.clamp(0.08, 0.9));
    // De un sprint vencido los días llegan hasta que venció.
    let cuando = if x.vencido > 0 { tr!("Al vencer") } else { tr!("Hoy") };
    let hoy_texto = format!("{cuando} · {}", s.days[r.hoy].remaining);
    // Va del lado que tiene lugar. A la izquierda va por debajo: la línea llega desde arriba.
    let de_hoy = if hoy.0 < 0.6 {
        rotulo(hoy_texto).left(relative(hoy.0)).ml(med(8.)).mt(med(-24.))
    } else {
        rotulo(hoy_texto).right(relative(1. - hoy.0)).mr(med(10.)).mt(med(4.))
    };
    let al_final = sigue.map(|v| rotulo(format!("~{}", r.al_final)).right_0().top(arriba(v[1].1)).mt(med(-24.)));
    div().flex().gap_2().child(escala(paso, t)).child(
        div()
            .flex_1()
            .min_w_0()
            .child(
                div()
                    .relative()
                    .h(med(ALTO))
                    .child(dibujo.absolute().size_full())
                    .child(de_hoy.top(arriba(hoy.1)))
                    .children(al_final)
                    .child(div().absolute().size_full().flex().children(dias)),
            )
            .child(div().flex().pt_2().text_size(med(12.)).text_color(t.apagado).children(abajo)),
    )
}

/// Los números de la izquierda del gráfico, de a `paso`.
fn escala(paso: usize, t: &Tema) -> Div {
    div()
        .relative()
        .flex_none()
        .w(med(28.))
        .h(med(ALTO))
        .text_size(med(12.))
        .text_color(t.apagado)
        .children((0..=4).map(|k| {
            div()
                .absolute()
                .right_0()
                .top(relative(k as f32 / 4.))
                .mt(med(-9.))
                .child((paso * (4 - k)).to_string())
        }))
}

fn cerradas(s: &Sprint, promedio: f64, t: &Tema) -> Div {
    let techo = s.days.iter().map(|d| d.closed).max().unwrap_or(0).max(1) as f32;
    let cada = s.days.len().div_ceil(10).max(1);
    let alto = 1. - promedio as f32 / techo;
    let (apagado, linea) = (t.apagado, t.linea);
    let dibujo = canvas(
        |_, _, _| (),
        move |b, _, window, _| {
            trazo(&[(0., 1.), (1., 1.)], 1., false, linea, b, window);
            if (0. ..1.).contains(&alto) {
                trazo(&[(0., alto), (1., alto)], 1.5, true, apagado, b, window);
            }
        },
    );
    let columnas = s.days.iter().enumerate().map(|(i, d)| {
        let texto = format!("{}: {}", s.fecha(d.day), cierres(d.closed));
        div()
            .id(("cerradas", i))
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .h_full()
            .items_center()
            .justify_end()
            .tooltip(cartel(texto))
            .when(d.closed > 0, |c| {
                c.child(div().text_size(med(12.)).child(d.closed.to_string())).child(
                    div()
                        .w(relative(0.7))
                        .max_w(med(24.))
                        .h(med((ALTO - 20.) * d.closed as f32 / techo))
                        .rounded_t(med(4.))
                        .bg(t.bien),
                )
            })
    });
    let abajo = s.days.iter().enumerate().map(|(i, d)| {
        let dia = s.fecha(d.day);
        let texto = if i % cada == 0 {
            dia.split(' ').next().unwrap_or_default().to_string()
        } else {
            String::new()
        };
        centrado(texto)
    });
    div()
        .child(
            div()
                .relative()
                .h(med(ALTO))
                // El lugar de arriba es para el número de la columna más alta: la línea se mide sobre lo mismo que las columnas.
                .child(div().absolute().inset_0().flex().children(columnas))
                .child(dibujo.absolute().top(med(20.)).left_0().w_full().h(med(ALTO - 20.))),
        )
        .child(div().flex().pt_2().text_size(med(12.)).text_color(t.apagado).children(abajo))
}

fn equipo(s: &Sprint, ancho: f32, t: &Tema) -> Div {
    let dos = ancho >= ANCHO;
    let mide = if dos { ancho / 2. - 60. } else { ancho - 40. };
    let mas = s
        .by_person
        .iter()
        .chain(&s.by_module)
        .map(|g| g.n.todas())
        .max()
        .unwrap_or(1)
        .max(1);
    let grupo = |titulo: &'static str, v: &[Parte], pie: Option<&'static str>| {
        let filas = v.iter().enumerate().map(|(i, g)| {
            let todas = g.n.todas();
            let parte = todas as f32 / mas as f32;
            let largo = (mide - 110. - 80. - 24.).max(40.) * parte;
            let nadie = g.name == "Sin asignar";
            div()
                .flex()
                .items_center()
                .gap_3()
                .min_h(med(36.))
                .child(
                    div()
                        .w(med(110.))
                        .flex_none()
                        .truncate()
                        .when(nadie, |d| d.text_color(t.apagado))
                        .child(if nadie { tr!("Sin asignar").to_string() } else { g.name.clone() }),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(partida(format!("{titulo}-{i}"), &etapas(&g.n, t), largo, 20., t).w(relative(parte))),
                )
                .child(div().w(med(80.)).flex_none().text_color(t.apagado).text_right().child(trf!(
                    "{} de {todas}",
                    "{} of {todas}",
                    g.n.done
                )))
        });
        cuadro(titulo, t)
            .child(leyenda(etapas(&Cuantas::default(), t).map(|p| (p.0.to_string(), p.2)), t))
            .when(v.is_empty(), |d| d.child(nota(tr!("Nada para mostrar."), t)))
            .child(div().flex().flex_col().children(filas))
            .children(pie.map(|x| nota(x, t)))
    };
    let linea = s.tiempo().map(|x| {
        let donde = if x.vencido > 0 {
            trf!("Venció hace {}", "Ended {} ago", dias(x.vencido))
        } else {
            trf!("Pasaron {} de {}", "{} of {} elapsed", x.pasaron, dias(x.largo))
        };
        cuadro(tr!("Línea de tiempo"), t).child(barra(x.pct as f32, t.acento, t)).child(
            div()
                .flex()
                .justify_between()
                .gap_3()
                .text_size(med(12.))
                .text_color(t.apagado)
                .child(trf!("{} · inicio", "{} · start", s.fecha(s.sprint.start)))
                .child(trf!(
                    "{donde} · {} de {} cerradas",
                    "{donde} · {} of {} closed",
                    s.counts.done,
                    s.total
                ))
                .child(trf!("{} · fin", "{} · end", s.fecha(s.sprint.end))),
        )
    });
    let modulo = tr!("El módulo sale del prefijo del título, como CLI o INV. El número es lo cerrado sobre el total.");
    columna().children(linea).child(al_lado(
        vec![
            grupo(tr!("Por persona"), &s.by_person, None),
            grupo(tr!("Por módulo"), &s.by_module, Some(modulo)),
        ],
        dos,
    ))
}

fn cierres(n: usize) -> String {
    format!("{n} {}", if n == 1 { tr!("cerrada") } else { tr!("cerradas") })
}

fn etapas(n: &Cuantas, t: &Tema) -> [(&'static str, usize, Hsla); 3] {
    [
        (tr!("Hecho"), n.done, t.bien),
        (tr!("En curso"), n.doing, t.acento),
        (tr!("Por hacer"), n.todo, t.apagado),
    ]
}

// -------------------------------------------------------------------- piezas de esta pantalla

fn columna() -> Div {
    div().flex().flex_col().gap_4()
}

fn al_lado(v: Vec<Div>, dos: bool) -> Div {
    if dos {
        div()
            .flex()
            .gap_4()
            .children(v.into_iter().map(|d| d.flex_1().flex_basis(med(0.)).min_w_0()))
    } else {
        columna().children(v)
    }
}

fn titulo(s: &Sprint, t: &Tema) -> Div {
    let fechas = match s.tiempo() {
        Some(x) => trf!(
            "{} al {} · {}",
            "{} to {} · {}",
            s.fecha(s.sprint.start),
            s.fecha(s.sprint.end),
            dias(x.largo)
        ),
        None => tr!("Jira no tiene las fechas de este sprint").into(),
    };
    let queda = s.tiempo().map(|x| match (x.vencido, x.quedan) {
        (0, 0) => estado(tr!("Termina hoy"), t.aviso, t),
        (0, 1) => estado(tr!("Queda 1 día"), t.aviso, t),
        (0, n) => estado(trf!("Quedan {n} días", "{n} days left"), t.bien, t),
        (n, _) => estado(trf!("Venció hace {}", "Ended {} ago", dias(n)), t.mal, t),
    });
    let cuantas = if s.subtasks {
        trf!("{} actividades, con subtareas", "{} work items, with subtasks", s.total)
    } else {
        trf!("{} tarjetas, sin subtareas", "{} issues, without subtasks", s.total)
    };
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x_3()
        .gap_y_1()
        .child(
            div()
                .text_size(med(16.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(s.sprint.name.clone()),
        )
        .children(queda)
        .child(div().text_color(t.apagado).child(format!("{fechas} · {cuantas}")))
}

fn cuadro(titulo: impl Into<SharedString>, t: &Tema) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_3()
        .p_4()
        .rounded_lg()
        .bg(t.barra)
        .border_1()
        .border_color(t.linea)
        .child(div().font_weight(FontWeight::SEMIBOLD).child(titulo.into()))
}

fn numero(rotulo: &'static str, valor: String, nota: impl Into<SharedString>, t: &Tema) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .p_4()
        .rounded_lg()
        .bg(t.barra)
        .border_1()
        .border_color(t.linea)
        .child(div().text_color(t.apagado).child(rotulo))
        .child(div().text_size(med(24.)).font_weight(FontWeight::SEMIBOLD).child(valor))
        .child(div().text_size(med(12.)).text_color(t.apagado).child(nota.into()))
}

/// En renglones parejos: todos miden lo mismo, entren cuantos entren.
fn numeros(v: Vec<Div>, ancho: f32) -> Div {
    let total = v.len();
    let por_renglon = match (ancho / 180.) as usize {
        n if n >= total => total,
        n if n >= 3 && total > 4 => 3,
        _ => 2,
    };
    let mut v = v.into_iter();
    let renglones = (0..total.div_ceil(por_renglon)).map(|_| {
        let mut r: Vec<Div> = v.by_ref().take(por_renglon).collect();
        r.resize_with(por_renglon, div);
        div()
            .flex()
            .gap_3()
            .children(r.into_iter().map(|d| d.flex_1().flex_basis(med(0.)).min_w_0()))
    });
    div().flex().flex_col().gap_3().children(renglones)
}

fn medidor(rotulo: &'static str, valor: String, pct: i64, c: Hsla, t: &Tema) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .flex()
                .justify_between()
                .gap_3()
                .child(div().text_color(t.apagado).child(rotulo))
                .child(valor),
        )
        .child(barra(pct as f32, c, t))
}

fn nota(texto: impl Into<SharedString>, t: &Tema) -> Div {
    div().text_size(med(12.)).text_color(t.apagado).child(texto.into())
}

fn leyenda(v: impl IntoIterator<Item = (String, Hsla)>, t: &Tema) -> Div {
    let cada = v.into_iter().map(|(texto, c)| {
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(div().size(med(9.)).flex_none().rounded(med(2.)).bg(c))
            .child(texto)
    });
    div()
        .flex()
        .flex_wrap()
        .gap_x_4()
        .gap_y_1()
        .text_size(med(12.))
        .text_color(t.apagado)
        .children(cada)
}

/// Un todo partido en partes, con el número adentro de las que tienen lugar. Las demás lo dicen al pasar el ratón.
fn partida(id: impl Into<SharedString>, partes: &[(&'static str, usize, Hsla)], ancho: f32, alto: f32, t: &Tema) -> Div {
    let id: SharedString = id.into();
    let total = partes.iter().map(|p| p.1).sum::<usize>().max(1) as f32;
    let cada: Vec<AnyElement> = partes
        .iter()
        .filter(|p| p.1 > 0)
        .map(|(nombre, n, c)| {
            let parte = *n as f32 / total;
            let entra = ancho * parte >= 14. + 8. * n.to_string().len() as f32;
            div()
                .id(SharedString::from(format!("{id}-{nombre}")))
                .flex()
                .items_center()
                .h_full()
                .w(relative(parte))
                .min_w(med(3.))
                .px(med(if entra { 6. } else { 0. }))
                .rounded(med(4.))
                .bg(*c)
                .text_size(med(12.))
                .text_color(tinta_sobre(*c))
                .children(entra.then(|| n.to_string()))
                .tooltip(cartel(format!("{nombre}: {n}")))
                .into_any_element()
        })
        .collect();
    let vacia = cada.is_empty();
    div()
        .flex()
        .gap(med(HUECO))
        .h(med(alto))
        .when(vacia, |d| d.rounded(med(4.)).bg(t.linea))
        .children(cada)
}

/// Un texto centrado en su franja, que puede ser más angosta que él.
fn centrado(texto: String) -> Div {
    div()
        .flex()
        .flex_1()
        .min_w_0()
        .h(med(18.))
        .justify_center()
        .child(div().flex_none().whitespace_nowrap().child(texto))
}

/// Los puntos van de 0 a 1, sobre el lugar que tenga el dibujo.
fn trazo(puntos: &[(f32, f32)], ancho: f32, cortado: bool, c: Hsla, b: Bounds<Pixels>, window: &mut Window) {
    if puntos.len() < 2 {
        return;
    }
    let mut p = PathBuilder::stroke(px(ancho) * zoom(window));
    if cortado {
        p = p.dash_array(&[px(6.) * zoom(window), px(4.) * zoom(window)]);
    }
    for (i, x) in puntos.iter().enumerate() {
        let x = lugar(*x, b);
        if i == 0 { p.move_to(x) } else { p.line_to(x) }
    }
    if let Ok(p) = p.build() {
        window.paint_path(p, c);
    }
}

fn lugar((x, y): (f32, f32), b: Bounds<Pixels>) -> gpui::Point<Pixels> {
    point(b.left() + b.size.width * x, b.top() + b.size.height * y)
}

/// Con un borde del color del fondo, para que se vea donde cruza una línea.
fn redondel(donde: (f32, f32), c: Hsla, fondo: Hsla, b: Bounds<Pixels>, window: &mut Window) {
    let centro = lugar(donde, b);
    for (radio, c) in [(6., fondo), (4., c)] {
        let radio = px(radio) * zoom(window);
        let caja = Bounds::centered_at(centro, gpui::size(radio * 2., radio * 2.));
        window.paint_quad(gpui::fill(caja, c).corner_radii(radio));
    }
}
