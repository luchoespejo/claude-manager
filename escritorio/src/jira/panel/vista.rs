//! El dibujo del panel de Jira: la cabecera, los filtros, la lista y el detalle.
use gpui::{
    AnyElement, ClickEvent, Context, Div, EventEmitter, InteractiveElement, IntoElement, MouseButton, MouseDownEvent, ParentElement,
    Render, SharedString, StatefulInteractiveElement, Styled, Window, div, list, prelude::FluentBuilder,
};

use super::{Abierta, COLUMNAS, FILTROS, MAX_NOVEDADES, Panel, TOPE};
use crate::{
    derecho::Pedir,
    fecha,
    jira::{Tarjeta, Vista, urgencia},
    medida::med,
    menu::Item,
    piezas::{accion, caja, desplegable, estado, falla, pestana, punto, segmento, tilde},
    tabla::{self, Columna, Fila, Medidas, celda, que_entran},
    tema::{Tema, color},
    ventana::{Ventana, acercar, cartel, icono},
};

const ANGOSTO: f32 = 900.; // con menos, los filtros van en un menú

impl Panel {
    fn items_novedades(&self, cx: &Context<Self>) -> Vec<Item> {
        let sin_ver: Vec<String> = self.de_la_cuenta(&self.cual).filter(|n| !n.seen).map(|n| n.id.clone()).collect();
        let tinta = cx.global::<Tema>().acento;
        let mut v: Vec<Item> = self
            .de_la_cuenta(&self.cual)
            .take(MAX_NOVEDADES)
            .map(|n| {
                let ver = n.clone();
                let i = Item::new(format!("{} · {}", n.texto(), n.summary), move |v, window, cx| {
                    v.ver_novedad(&ver, window, cx)
                })
                .icono("campana");
                if n.seen { i } else { i.color(tinta) }
            })
            .collect();
        let (este, nada) = (cx.weak_entity(), sin_ver.is_empty());
        v.push(
            Item::new(tr!("Marcar todo como visto"), move |_, _, cx| {
                este.update(cx, |p, cx| p.vistas(sin_ver.clone(), cx)).ok();
            })
            .icono("tilde")
            .apagado(nada)
            .raya(),
        );
        v
    }

    fn cabeza(&self, cx: &mut Context<Self>) -> Div {
        let t = cx.global::<Tema>();
        let vista = self.costumbre().vista;
        let (cargando, leido) = match vista {
            Vista::Sprint => self.sprints.cuando(),
            _ => (self.cargando(), self.datos.fetched_at / 1000),
        };
        let cuando = match (cargando, leido) {
            (true, _) => tr!("Consultando Jira…").to_string(),
            (_, 0) => String::new(),
            (_, at) => trf!("Actualizado {}", "Updated {}", fecha::hace(at)),
        };
        let vistas = [
            (Vista::Lista, tr!("Lista")),
            (Vista::Tablero, tr!("Tablero")),
            (Vista::Sprint, "Sprint"),
        ]
        .map(|(v, texto)| {
            segmento(texto, texto, 0, vista == v, t).on_click(cx.listener(move |p, _, window, cx| p.ver_como(v, window, cx)))
        });
        let nombre = self.cuenta().map_or("Jira".into(), |c| c.name.clone());
        let punto = self
            .cuenta()
            .map(|c| div().size(med(10.)).flex_none().rounded_full().bg(color(&c.color, t.acento)));
        let sin_ver = self.sin_ver(&self.cual);
        let novedades = match sin_ver {
            0 => tr!("sin novedades").to_string(),
            n => trf!("{n} sin ver", "{n} unseen"),
        };
        let hay = self.de_la_cuenta(&self.cual).next().is_some();
        tabla::cabecera(nombre, punto, cuando, t)
            .child(
                div()
                    .flex()
                    .flex_none()
                    .w(med(228.))
                    .h(med(32.))
                    .p(med(2.))
                    .rounded_md()
                    .border_1()
                    .border_color(t.linea)
                    .children(vistas),
            )
            .child(
                desplegable("jira-novedades", tr!("Novedades:"), novedades, t)
                    .when(sin_ver > 0, |d| d.border_color(t.acento))
                    .when(!hay, |d| d.opacity(0.5))
                    .on_click(cx.listener(move |p, e: &ClickEvent, _, cx| {
                        if hay {
                            let (items, donde) = (p.items_novedades(cx), e.position());
                            Self::pedir(cx, move |v, window, cx| {
                                v.abrir_menu(tr!("Lo que pasó en Jira").into(), items.clone(), donde, window, cx)
                            });
                        }
                    })),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .gap_1()
                    .child(
                        accion("jira-actualizar", "reiniciar", t.apagado, t)
                            .tooltip(cartel(tr!("Volver a consultar Jira")))
                            .on_click(cx.listener(|p, _, _, cx| {
                                p.vistas.clear();
                                p.leer(true, cx);
                            })),
                    )
                    .child(
                        accion("jira-volver", "cerrar", t.apagado, t)
                            .tooltip(cartel(tr!("Volver a la sesión (Esc)")))
                            .on_click(cx.listener(|_, _, _, cx| Self::pedir(cx, |v, window, cx| v.ver_sesion(window, cx)))),
                    ),
            )
    }

    fn filtros(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let t = cx.global::<Tema>();
        let c = self.costumbre();
        let vinculadas = self.claves().len();
        let elegir: AnyElement = if self.ancho < ANGOSTO {
            let cual = FILTROS.iter().find(|f| f.0 == c.filtro).unwrap_or(&FILTROS[0]).1;
            desplegable("jira-filtro", "", tr!(cual), t)
                .on_click(cx.listener(|p, e: &ClickEvent, _, cx| {
                    let (este, donde, filtro) = (cx.weak_entity(), e.position(), p.costumbre().filtro);
                    let items: Vec<Item> = FILTROS
                        .iter()
                        .map(|(id, texto)| {
                            let este = este.clone();
                            Item::new(tr!(texto), move |_, _, cx| {
                                este.update(cx, |p, cx| p.filtrar(id, cx)).ok();
                            })
                            .marcado(filtro == *id)
                        })
                        .collect();
                    Self::pedir(cx, move |v, window, cx| {
                        v.abrir_menu(tr!("Qué tarjetas se ven").into(), items.clone(), donde, window, cx)
                    });
                }))
                .into_any_element()
        } else {
            let cada = FILTROS.iter().map(|(id, texto)| {
                pestana(tr!(texto), c.filtro == *id, t)
                    .flex_none()
                    .gap(med(6.))
                    .when(*id == "keys", |d| {
                        d.child(div().text_size(med(12.)).text_color(t.apagado).child(vinculadas.to_string()))
                    })
                    .on_click(cx.listener(|p, _, _, cx| p.filtrar(id, cx)))
            });
            div().flex().h_full().gap_5().children(cada).into_any_element()
        };
        // Lo que tiene sesión se ve siempre entero: el sprint no lo recorta.
        let vale = c.filtro != "keys";
        let sprint = div()
            .id("jira-sprint")
            .flex()
            .flex_none()
            .items_center()
            .gap_2()
            .text_color(t.apagado)
            .child(tilde(c.sprint && vale, t))
            .child(tr!("Sprint actual"))
            .when(!vale, |d| d.opacity(0.4))
            .when(vale, |d| {
                d.cursor_pointer().on_click(cx.listener(|p, _, _, cx| {
                    p.acomodar(|c| c.sprint = !c.sprint, cx);
                    p.empezar(cx);
                }))
            });
        tabla::barra(t)
            .child(elegir)
            .child(div().flex_1())
            .child(sprint)
            .child(
                div()
                    .flex()
                    .w(med(280.))
                    .min_w(med(120.))
                    .child(caja(&self.buscador, false, window, cx)),
            )
    }

    fn celda(&self, c: &Columna, x: &Tarjeta, t: &Tema) -> Div {
        let d = celda(c.ancho)
            .flex()
            .items_center()
            .gap_2()
            .text_size(med(12.5))
            .text_color(t.apagado);
        let texto = |d: Div, x: &str| d.child(div().min_w_0().truncate().child(x.to_string()));
        match c.id {
            "estado" => d.child(estado(x.status.clone(), x.tinta(t), t).flex_shrink_1().min_w_0().truncate()),
            "prioridad" if x.priority.is_empty() => d.text_color(t.tenue).child("—"),
            "prioridad" => texto(d.child(punto(urgencia(&x.priority, t))), &x.priority),
            "asignado" if x.assignee.is_empty() => d.text_color(t.tenue).child(tr!("Sin asignar")),
            "asignado" => texto(d, &x.assignee),
            _ => texto(d, &fecha::hace(x.updated / 1000)),
        }
    }

    fn fila(&self, i: usize, ancho: f32, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.global::<Tema>();
        let Some(f) = self.tabla.filas.get(i) else {
            return div().into_any_element();
        };
        let i = match f {
            Fila::Cosa(i) => *i,
            Fila::Grupo(g) => {
                let clave = self.tabla.grupos[*g].clave.clone();
                let (este, primero, ultimo) = (clave.clone(), *g == 0, *g + 1 == self.tabla.grupos.len());
                return self
                    .tabla
                    .cabeza(*g, t)
                    .on_click(cx.listener(move |p, _, _, cx| {
                        p.tabla.plegar(&clave);
                        p.armar(true, cx);
                    }))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |p, e: &MouseDownEvent, _, cx| {
                            let (items, donde) = (p.items_estado(&este, primero, ultimo, cx), e.position);
                            let titulo = este.clone();
                            Self::pedir(cx, move |v, window, cx| {
                                v.abrir_menu(titulo.clone(), items.clone(), donde, window, cx)
                            });
                        }),
                    )
                    .into_any_element();
            }
        };
        let x = &self.datos.issues[i];
        let abierta = self.abierta.as_ref().is_some_and(|a| a.tarjeta.key == x.key);
        let sesiones = self.sesiones(&self.cual, &x.key).len();
        let mut detalle = vec![x.proyecto().to_string()];
        detalle.extend(x.labels.iter().take(3).cloned());
        let (abre, menu) = (x.clone(), x.clone());
        tabla::renglon(("tarjeta", i), abierta, self.tabla.marcada == Some(i), t)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(div().flex_none().text_color(t.apagado).child(x.key.clone()))
                            .child(div().min_w_0().truncate().child(x.summary.clone())),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .text_size(med(12.))
                            .text_color(t.apagado)
                            .when(sesiones > 0, |d| {
                                let texto = if sesiones == 1 {
                                    tr!("con sesión").into()
                                } else {
                                    trf!("{sesiones} sesiones", "{sesiones} sessions")
                                };
                                d.child(
                                    div()
                                        .flex()
                                        .flex_none()
                                        .items_center()
                                        .gap_1()
                                        .text_color(acercar(t.acento, t))
                                        .child(icono("claude", t.acento).size(med(12.)))
                                        .child(texto),
                                )
                            })
                            .child(div().min_w_0().truncate().child(detalle.join(" · "))),
                    ),
            )
            .children(que_entran(&COLUMNAS, ancho).into_iter().map(|c| self.celda(c, x, t)))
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

    pub(in crate::jira) fn items_estado(&self, estado: &str, primero: bool, ultimo: bool, cx: &Context<Self>) -> Vec<Item> {
        let correr = |texto: &'static str, abajo: bool| {
            let (este, estado) = (cx.weak_entity(), estado.to_string());
            Item::new(texto, move |_, _, cx| {
                este.update(cx, |p, cx| p.correr(&estado, abajo, cx)).ok();
            })
        };
        let este = cx.weak_entity();
        let (antes, despues) = match self.costumbre().vista {
            Vista::Tablero => (tr!("Mover a la izquierda"), tr!("Mover a la derecha")),
            _ => (tr!("Subir este estado"), tr!("Bajar este estado")),
        };
        vec![
            correr(antes, false).apagado(primero),
            correr(despues, true).apagado(ultimo),
            Item::new(tr!("Volver al orden de siempre"), move |_, _, cx| {
                este.update(cx, |p, cx| {
                    p.acomodar(|c| c.orden.clear(), cx);
                    p.armar(true, cx);
                })
                .ok();
            })
            .apagado(self.costumbre().orden.is_empty())
            .raya(),
        ]
    }

    pub(in crate::jira) fn falla_de_jira(&self, t: &Tema) -> Option<Div> {
        let e = &self.datos.error;
        (!e.is_empty()).then(|| falla(trf!("No se pudo consultar Jira: {e}", "Couldn't reach Jira: {e}"), t))
    }

    pub(in crate::jira) fn faltan(&self, t: &Tema) -> Option<Div> {
        (self.datos.issues.len() >= TOPE).then(|| tabla::al_pie(tr!("Se ven las 100 más recientes. Para llegar a otra, buscala."), t))
    }

    fn lista(&self, ancho: f32, cx: &mut Context<Self>) -> Div {
        let t = cx.global::<Tema>();
        let d = &self.datos;
        let caja = div().flex().flex_col().h_full().children(self.falla_de_jira(t));
        let nada = |texto: &'static str| div().px_5().py_4().text_color(t.apagado).child(texto);
        if self.cuentas.is_empty() {
            return caja.child(nada(tr!(
                "No hay ninguna cuenta de Jira conectada. Por ahora se agregan desde la ventana de siempre, en Ajustes."
            )));
        }
        if self.tabla.filas.is_empty() {
            let buscando = !self.buscador.read(cx).texto().trim().is_empty();
            return caja.child(nada(match self.costumbre().filtro.as_str() {
                _ if self.cargando() => tr!("Consultando Jira…"),
                _ if d.fetched_at == 0 => tr!("Todavía no se pudo traer nada."),
                _ if buscando => tr!("Ningún issue coincide con la búsqueda."),
                "keys" => tr!("Ninguna sesión tiene un issue de esta cuenta vinculado."),
                _ => tr!("Ningún issue coincide con el filtro elegido."),
            }));
        }
        caja.child(tabla::titulos("Issue", &que_entran(&COLUMNAS, ancho), t))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .child(list(self.tabla.estado.clone(), cx.processor(move |p, i, _, cx| p.fila(i, ancho, cx))).size_full()),
            )
            .children(self.faltan(t))
    }

    fn detalle(&self, a: &Abierta, solo: bool, cx: &mut Context<Self>) -> Div {
        let t = cx.global::<Tema>();
        let x = &a.tarjeta;
        let boton = |id: &'static str, ic: &'static str, ayuda: &'static str| accion(id, ic, t.apagado, t).tooltip(cartel(ayuda));
        let cerrar = |id, ic, ayuda| boton(id, ic, ayuda).on_click(cx.listener(|p: &mut Self, _, window, cx| p.cerrar(window, cx)));
        let (web, menu) = (x.url.clone(), x.clone());
        let sesiones = self.sesiones(&self.cual, &x.key);
        let con_sesiones = (!sesiones.is_empty()).then(|| {
            let encima = t.encima;
            let cada = sesiones.into_iter().map(|s| {
                let id = s.sesion.clone();
                div()
                    .id(SharedString::from(format!("ir-{}", s.sesion)))
                    .flex()
                    .items_center()
                    .gap_1()
                    .max_w_full()
                    .px(med(6.))
                    .py(med(2.))
                    .rounded_md()
                    .cursor_pointer()
                    .hover(move |d| d.bg(encima))
                    .text_color(acercar(t.acento, t))
                    .child(icono("claude", t.acento))
                    .child(div().min_w_0().truncate().child(s.nombre))
                    .tooltip(cartel(tr!("Ir a la sesión")))
                    .on_click(cx.listener(move |_, _, _, cx| {
                        let id = id.clone();
                        Self::pedir(cx, move |v, window, cx| v.elegir(id.clone(), window, cx));
                    }))
            });
            // El relleno de cada una sale del renglón, así el texto queda alineado con los demás datos.
            dato(
                tr!("Sesiones"),
                div().flex().flex_wrap().min_w_0().ml(med(-6.)).children(cada).into_any_element(),
                t,
            )
        });
        let datos = datos(x, &self.cual, cx).children(con_sesiones);
        let suya = x.clone();
        let trabajar = desplegable("jira-trabajar", "", tr!("Trabajar con Claude"), t)
            .border_color(t.acento)
            .on_click(cx.listener(move |p, e: &ClickEvent, _, cx| {
                let (x, donde, cuenta) = (suya.clone(), e.position(), p.cual.clone());
                Self::pedir(cx, move |v, window, cx| {
                    let items = v.items_trabajar(&cuenta, &x, cx);
                    v.abrir_menu(tr!("En una sesión de Claude").into(), items, donde, window, cx)
                });
            }));
        let mut de_que = vec![x.key.clone()];
        de_que.extend([x.tipo.clone(), x.proyecto().to_string()].into_iter().filter(|s| !s.is_empty()));
        let cabeza = tabla::cabeza_detalle(t)
            .child(
                tabla::titulo_detalle(
                    x.summary.clone(),
                    solo.then(|| cerrar("jira-lista", "izquierda", tr!("Volver a la lista (Esc)"))),
                )
                .child(
                    boton("jira-mas", "puntos", tr!("Cambiar el estado, vincular, copiar…")).on_click(cx.listener(
                        move |p, e: &ClickEvent, _, cx| {
                            let (x, donde, cuenta) = (menu.clone(), e.position(), p.cual.clone());
                            Self::pedir(cx, move |v, window, cx| v.menu_tarjeta(&cuenta, &x, donde, window, cx));
                        },
                    )),
                )
                .child(
                    boton("jira-web", "afuera", tr!("Abrir en Jira")).on_click(cx.listener(move |_, _, _, cx| {
                        let u = web.clone();
                        Self::pedir(cx, move |v, _, cx| v.abrir_en("browser", &u, cx));
                    })),
                )
                .children((!solo).then(|| cerrar("jira-cerrar", "cerrar", tr!("Cerrar el detalle (Esc)")))),
            )
            .child(div().text_color(t.apagado).child(de_que.join(" · ")))
            .child(datos)
            .child(div().flex().pt_2().child(trabajar));
        let cuerpo = match (&a.visor, a.error.is_empty()) {
            (Some(x), _) => x.clone().into_any_element(),
            (_, true) => div()
                .px_5()
                .py_4()
                .text_color(t.apagado)
                .child(tr!("Trayendo la descripción…"))
                .into_any_element(),
            _ => falla(trf!("No se pudo traer la tarjeta: {}", "Couldn't fetch the issue: {}", a.error), t).into_any_element(),
        };
        div()
            .flex()
            .flex_col()
            .h_full()
            .child(cabeza)
            .child(div().flex_1().min_h_0().child(cuerpo))
    }
}

fn dato(rotulo: &'static str, valor: AnyElement, t: &Tema) -> Div {
    div()
        .flex()
        .items_center()
        .gap_3()
        .child(div().w(med(150.)).flex_none().text_color(t.apagado).child(rotulo))
        .child(div().flex().flex_1().min_w_0().items_center().gap_2().child(valor))
}

/// Lo que se sabe de una tarjeta. Vacío mientras solo se conoce la clave. El estado y a quién está asignada se cambian desde ahí mismo.
pub fn datos<V: EventEmitter<Pedir> + 'static>(x: &Tarjeta, cuenta: &str, cx: &Context<V>) -> Div {
    let t = cx.global::<Tema>();
    let texto = |s: String| div().min_w_0().truncate().child(s).into_any_element();
    let cambiable = |id: &'static str, ayuda: &'static str, valor: AnyElement| {
        let encima = t.encima;
        // El relleno sale del renglón, así el valor queda alineado con los demás.
        div()
            .id(id)
            .flex()
            .min_w_0()
            .items_center()
            .gap(med(6.))
            .mx(med(-6.))
            .my(med(-3.))
            .px(med(6.))
            .py(med(3.))
            .rounded_md()
            .cursor_pointer()
            .hover(move |d| d.bg(encima))
            .child(valor)
            .child(icono("abajo", t.apagado))
            .tooltip(cartel(ayuda))
    };
    let pedir = |hace: fn(&mut Ventana, &str, &Tarjeta, &mut Window, &mut Context<Ventana>)| {
        let (x, cuenta) = (x.clone(), cuenta.to_string());
        cx.listener(move |_, _: &ClickEvent, _, cx| {
            let (x, cuenta) = (x.clone(), cuenta.clone());
            cx.emit(Pedir::new(move |v, window, cx| hace(v, &cuenta, &x, window, cx)));
        })
    };
    let cambio = (x.status_changed > 0).then(|| dato(tr!("Último cambio de estado"), texto(fecha::hace(x.status_changed / 1000)), t));
    div().flex().flex_col().gap_2().pt_1().when(!x.status.is_empty(), |d| {
        let ficha = estado(x.status.clone(), x.tinta(t), t).into_any_element();
        let estado = cambiable("d-estado", tr!("Cambiar el estado en Jira"), ficha).on_click(pedir(Ventana::mover_tarjeta));
        let quien =
            cambiable("d-quien", tr!("Reasignar en Jira"), texto(x.quien().to_string())).on_click(pedir(Ventana::reasignar_tarjeta));
        d.child(dato(tr!("Estado"), estado.into_any_element(), t))
            .children(cambio)
            .child(dato(tr!("Asignada a"), quien.into_any_element(), t))
            .when(!x.priority.is_empty(), |d| {
                let p = div().flex().items_center().gap_2().child(punto(urgencia(&x.priority, t)));
                d.child(dato(tr!("Prioridad"), p.child(x.priority.clone()).into_any_element(), t))
            })
            .when(!x.labels.is_empty(), |d| {
                let cada = x.labels.iter().map(|l| crate::piezas::estado(l.clone(), t.apagado, t));
                d.child(dato(
                    tr!("Etiquetas"),
                    div().flex().flex_wrap().gap_1().children(cada).into_any_element(),
                    t,
                ))
            })
    })
}

impl Render for Panel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let m = Medidas::new(self.ancho, self.abierta.is_some());
        let vista = self.costumbre().vista;
        let lista = m.lista.map(|ancho| match vista {
            _ if self.cuentas.is_empty() => self.lista(ancho, cx),
            Vista::Sprint => self.sprint(ancho, cx),
            // Vacío o sin cargar se dice igual que en la lista.
            Vista::Tablero if !self.datos.issues.is_empty() => self.tablero(cx),
            _ => self.lista(ancho, cx),
        });
        let detalle = self.abierta.as_ref().map(|a| self.detalle(a, m.lista.is_none(), cx));
        let filtros = match vista {
            Vista::Sprint => self.filtros_sprint(cx),
            _ => self.filtros(window, cx),
        };
        let cabeza = self.cabeza(cx);
        let t = cx.global::<Tema>();
        tabla::pantalla(cabeza, filtros, lista, detalle, &m, t)
            .track_focus(&self.foco)
            .on_key_down(cx.listener(Self::tecla))
    }
}
