//! La lista de la izquierda: workspaces, repos y sesiones.
use super::*;
use crate::{
    api::Workspace,
    medida::med,
    piezas::{accion, insignia, segmento},
};

const FILTROS: [(&str, &str); 3] = [("todas", "Todas"), ("activas", "Activas"), ("inactivas", "Inactivas")];

/// Con el filtro en Activas: primero las que esperan a la persona, después las que trabajan y al final las que terminaron.
fn urgencia(s: &Sesion) -> usize {
    ["attention", "working"].iter().position(|e| *e == s.state).unwrap_or(2)
}

fn boton_nueva(cx: &Context<Ventana>) -> Stateful<Div> {
    let t = cx.global::<Tema>();
    let encima = t.encima;
    div()
        .id("b-nueva")
        .flex()
        .items_center()
        .gap_2()
        .h(med(32.))
        .px_2()
        .flex_1()
        .min_w_0()
        .rounded_md()
        .cursor_pointer()
        .hover(move |d| d.bg(encima))
        .child(icono("mas", t.apagado))
        .child(nombre(tr!("Nueva sesión")))
        .child(div().flex_none().text_size(med(11.)).text_color(t.apagado).child("Ctrl+Shift+N"))
        .on_click(cx.listener(|v, _, window, cx| v.abrir_nueva(None, window, cx)))
}

/// De donde se arrastra para cambiar el ancho; con doble clic vuelve al de siempre.
fn borde(cx: &Context<Ventana>) -> Stateful<Div> {
    let acento = cx.global::<Tema>().acento;
    div()
        .id("borde")
        .absolute()
        .top_0()
        .right_0()
        .h_full()
        .w(med(6.))
        .cursor_col_resize()
        .hover(move |d| d.bg(acento.opacity(0.5)))
        .on_drag(Borde, |_, _, _, cx| cx.new(|_| Empty))
        .on_click(cx.listener(|v, e: &gpui::ClickEvent, _, cx| {
            if e.click_count() == 2 {
                v.acomodo.ancho = ANCHO;
                v.acomodo.guardar();
                cx.notify();
            }
        }))
}

impl Ventana {
    /// La elegida se ve siempre: mirarla la da por vista, y sin esto desaparecería de «Activas» bajo el mouse.
    fn pasa(&self, s: &Sesion) -> bool {
        self.elegida.as_ref() == Some(&s.id)
            || match self.acomodo.filtro.as_str() {
                "activas" => s.activa(),
                "inactivas" => !s.activa(),
                _ => true,
            }
    }

    pub(super) fn del_workspace(&self, id: &str) -> Vec<&Sesion> {
        let mut v: Vec<&Sesion> = self.estado.sessions.iter().filter(|s| s.workspace == id && self.pasa(s)).collect();
        if self.acomodo.filtro == "activas" {
            v.sort_by_key(|s| urgencia(s));
        }
        v
    }

    pub(super) fn arbol(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let a_la_derecha = self.cartel_publicada(cx).unwrap_or_else(|| {
            let apagado = cx.global::<Tema>().apagado;
            let atajo = div().flex_none().text_size(med(11.)).text_color(apagado).child("Ctrl+,");
            atajo.into_any_element()
        });
        let filas: Vec<AnyElement> = self.estado.workspaces.iter().flat_map(|w| self.workspace(w, cx)).collect();
        let servicios = self.servicios(cx);
        let t = cx.global::<Tema>();
        let activas = self.estado.sessions.iter().filter(|s| s.activa()).count();
        let filtros = FILTROS.map(|(clave, texto)| {
            let cuenta = if clave == "activas" { activas } else { 0 };
            segmento(clave, tr!(texto), cuenta, self.acomodo.filtro == clave, t).on_click(cx.listener(move |v, _, _, cx| {
                v.acomodo.filtro = clave.into();
                v.acomodo.guardar();
                cx.notify();
            }))
        });
        let ver = accion("b-ver", "opciones", t.apagado, t)
            .tooltip(cartel(tr!("Temas y cómo se ve la lista")))
            .on_click(cx.listener(|v, e: &gpui::ClickEvent, window, cx| v.menu_lista(e.position(), window, cx)));
        let nada = filas.is_empty().then(|| {
            let texto = if self.acomodo.filtro == "activas" {
                tr!("Ninguna sesión activa")
            } else {
                tr!("Ninguna sesión inactiva")
            };
            div().px_4().py_3().text_color(t.apagado).child(texto)
        });
        div()
            .relative()
            .w(med(self.acomodo.ancho))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .bg(t.barra)
            .border_r_1()
            .border_color(t.linea)
            .child(div().flex().flex_none().items_center().h(med(40.)).px_2().child(boton_nueva(cx)))
            .child(servicios)
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap_1()
                    .h(med(44.))
                    .px_2()
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .h(med(30.))
                            .p(med(2.))
                            .rounded_lg()
                            .border_1()
                            .border_color(t.linea)
                            .children(filtros),
                    )
                    .child(ver),
            )
            .child(
                div()
                    .id("arbol")
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .overflow_y_scroll()
                    .pb_2()
                    .children(filas)
                    .children(nada),
            )
            .child(
                div().flex_none().py_1().border_t_1().border_color(t.linea).child(
                    fila("ajustes".into(), med(30.), med(8.), self.centro == Centro::Ajustes, t)
                        .child(icono("ajustes", t.apagado).size(med(15.)))
                        .child(nombre(tr!("Ajustes")))
                        .child(a_la_derecha)
                        .on_click(cx.listener(|v, _, window, cx| v.ver_ajustes(window, cx))),
                ),
            )
            .child(borde(cx))
    }

    /// Lo que no es de ninguna sesión: siempre arriba, no depende del workspace que se mire.
    fn servicios(&self, cx: &mut Context<Self>) -> Div {
        let t = cx.global::<Tema>();
        let saltar = fila("saltar".into(), med(30.), med(8.), false, t)
            .child(icono("buscar", t.apagado).size(med(15.)))
            .child(nombre(tr!("Saltar a…")))
            .child(div().flex_none().text_size(med(11.)).text_color(t.apagado).child("Ctrl+Shift+P"))
            .on_click(cx.listener(|v, _, window, cx| v.saltar(window, cx)));
        let mut filas = vec![saltar.into_any_element(), self.fila_prs(cx)];
        filas.extend(self.filas_jira(cx));
        filas.extend(self.fila_pcs(cx));
        let t = cx.global::<Tema>();
        div()
            .flex()
            .flex_col()
            .flex_none()
            .pb_2()
            .border_b_1()
            .border_color(t.linea)
            .children(filas)
    }

    fn workspace(&self, w: &Workspace, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let suyas = self.del_workspace(&w.id);
        // Filtrando, un workspace sin nada que mostrar es ruido.
        if suyas.is_empty() && self.acomodo.filtro != "todas" {
            return vec![];
        }
        let (id, plegado) = (w.id.clone(), w.collapsed);
        let t = cx.global::<Tema>();
        let (grupo, encima) = (SharedString::from(format!("g-{}", w.id)), t.elegido);
        let (para, este, destino) = (w.id.clone(), w.clone(), w.id.clone());
        let mas = accion(SharedString::from(format!("mas-{}", w.id)), "mas", t.apagado, t)
            .size(med(22.))
            .opacity(0.) // aparece al pasar por el workspace, para no llenar la lista de botones
            .group_hover(grupo.clone(), |d| d.opacity(1.))
            .tooltip(cartel(tr!("Nueva sesión en este workspace")))
            .on_click(cx.listener(move |v, _, window, cx| {
                cx.stop_propagation(); // que no pliegue el workspace
                v.abrir_nueva(Some(para.clone()), window, cx);
            }));
        let cabeza = fila(format!("ws-{}", w.id), med(30.), med(8.), false, t)
            .group(grupo)
            .child(icono(if plegado { "derecha" } else { "abajo" }, t.apagado))
            .child(div().size(med(10.)).rounded(med(3.)).flex_none().bg(color(&w.color, t.acento)))
            .child(nombre(&w.name).font_weight(FontWeight::SEMIBOLD))
            .child(mas)
            .children(espera(&suyas, plegado, t))
            .child(cantidad(suyas.len(), t))
            .drag_over::<Llevada>(move |d, _, _, _| d.bg(encima))
            .on_drop(cx.listener(move |v, l: &Llevada, _, cx| v.mover(l.0.clone(), destino.clone(), cx)))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |v, e: &gpui::MouseDownEvent, window, cx| v.menu_workspace(&este, e.position, window, cx)),
            )
            .on_click(cx.listener(move |v, _, _, cx| {
                if let Some(w) = v.estado.workspaces.iter_mut().find(|w| w.id == id) {
                    w.collapsed = !plegado; // se pliega ya; la confirmación del servidor llega después
                }
                v.pedir("PATCH", format!("/api/workspaces/{id}"), json!({"collapsed": !plegado}), cx);
                cx.notify();
            }));
        let mut filas = vec![cabeza.into_any_element()];
        if plegado {
            return filas;
        }
        for (raiz, items) in por_repo(&suyas) {
            if items.len() == 1 {
                filas.push(self.fila_sesion(items[0], false, cx));
                continue;
            }
            let clave = format!("{}:{raiz}", w.id);
            let cerrado = self.plegados.contains(&clave);
            let t = cx.global::<Tema>();
            let titulo = items[0].git.as_ref().map(|g| g.name.clone()).unwrap_or_default();
            let (ws, repo, carpeta) = (w.id.clone(), titulo.clone(), raiz.clone());
            filas.push(
                fila(format!("repo-{clave}"), med(28.), med(22.), false, t)
                    .child(icono(if cerrado { "derecha" } else { "abajo" }, t.tenue))
                    .child(icono("repo", t.apagado))
                    .child(nombre(&titulo).font_weight(FontWeight::SEMIBOLD))
                    .children(espera(&items, cerrado, t))
                    .child(cantidad(items.len(), t))
                    .tooltip(cartel(corta(&raiz)))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |v, e: &gpui::MouseDownEvent, window, cx| {
                            v.menu_repo(&ws, &repo, &carpeta, e.position, window, cx)
                        }),
                    )
                    .on_click(cx.listener(move |v, _, _, cx| {
                        if !v.plegados.remove(&clave) {
                            v.plegados.insert(clave.clone());
                        }
                        cx.notify();
                    }))
                    .into_any_element(),
            );
            if !cerrado {
                filas.extend(items.iter().map(|s| self.fila_sesion(s, true, cx)));
            }
        }
        filas
    }

    /// La cuenta de una sesión, como se haya elegido verla.
    pub(super) fn cuenta(&self, s: &Sesion, t: &Tema) -> Option<AnyElement> {
        let c = self.cuentas.get(&s.profile)?;
        let (texto, tinta) = (c.nombre(), color(&c.color, t.apagado));
        let d = match self.acomodo.cuenta.as_str() {
            "nombre" => div().text_size(med(11.)).text_color(acercar(tinta, t)).child(texto.to_string()),
            "punto" => div().size(med(8.)).rounded(med(2.)).bg(tinta),
            _ => insignia(texto, tinta, t),
        };
        let id = SharedString::from(format!("cuenta-{}", s.id));
        Some(
            div()
                .id(id)
                .flex_none()
                .child(d)
                .tooltip(cartel(trf!("Cuenta {texto}", "Account {texto}")))
                .into_any_element(),
        )
    }

    fn fila_sesion(&self, s: &Sesion, en_repo: bool, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.global::<Tema>();
        let elegida = self.en_sesion() && self.elegida.as_ref() == Some(&s.id);
        let (id, del_menu, del_medio) = (s.id.clone(), s.id.clone(), s.id.clone());
        let (donde, ic) = match &s.git {
            Some(g) => {
                let rama = if g.branch.is_empty() {
                    tr!("sin rama").into()
                } else {
                    g.branch.clone()
                };
                (rama, Some(if g.worktree { "worktree" } else { "rama" }))
            }
            None => (ultimo(&s.cwd), None),
        };
        let estado = tinta_estado(s, t).map(|c| (texto_estado(s), c)).filter(|(e, _)| !e.is_empty());
        let agentes = s.agents.len() + s.background.len();
        let titulo = s.titulo();
        fila(
            format!("s-{}", s.id),
            med(42.),
            if en_repo { med(40.) } else { med(26.) },
            elegida,
            t,
        )
        .child(marca(s, t))
        // Los iconos van en el primer renglón: el segundo queda entero para la rama, que es lo que más se corta.
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(med(6.))
                        .h(med(19.))
                        .child(nombre(&titulo).font_weight(FontWeight::SEMIBOLD))
                        .when(agentes > 0, |d| {
                            let n = div().text_size(med(11.)).text_color(t.apagado).child(agentes.to_string());
                            let e = div().id("agentes").flex().flex_none().items_center().gap(med(3.));
                            let texto = if agentes == 1 {
                                tr!("Un agente en marcha")
                            } else {
                                tr!("Agentes en marcha")
                            };
                            d.child(e.child(icono("robot", t.apagado)).child(n).tooltip(cartel(texto)))
                        })
                        .children(s.jira.as_ref().map(|j| {
                            let e = div().id("jira").flex_none().child(icono("tarjeta", t.apagado));
                            e.tooltip(cartel(trf!("Tarjeta {}", "Issue {}", j.key)))
                        }))
                        .when(s.skip_permissions, |d| {
                            let e = div().id("escudo").flex_none().child(icono("escudo", t.aviso));
                            d.child(e.tooltip(cartel(tr!("Permiso total: claude no pregunta antes de actuar"))))
                        })
                        .children(self.cuenta(s, t)),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .text_size(med(11.))
                        .text_color(t.apagado)
                        .children(ic.map(|i| icono(i, t.apagado).size(med(12.))))
                        .child(div().min_w_0().truncate().child(donde))
                        .children(estado.map(|(txt, c)| div().flex_none().text_color(acercar(c, t)).child(format!("· {txt}")))),
                ),
        )
        .on_drag(Llevada(s.id.clone()), move |_, _, _, cx| {
            let vez = cx.global::<Tapada>().vez;
            cx.new(|_| Cartel {
                texto: titulo.clone().into(),
                vez,
            })
        })
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |v, e: &gpui::MouseDownEvent, window, cx| v.menu_sesion(&del_menu, e.position, window, cx)),
        )
        .on_mouse_down(
            MouseButton::Middle,
            cx.listener(move |v, _, window, cx| v.cerrar_sesion(&del_medio, window, cx)),
        )
        .on_click(cx.listener(move |v, e: &gpui::ClickEvent, window, cx| {
            if e.click_count() == 2 {
                v.renombrar(&id, window, cx);
            } else {
                v.elegir(id.clone(), window, cx);
            }
        }))
        .into_any_element()
    }
}

fn cantidad(n: usize, t: &Tema) -> Div {
    div().flex_none().text_size(med(11.)).text_color(t.apagado).child(n.to_string())
}

/// Plegado no se ve quién espera: se avisa en la cabecera.
fn espera(suyas: &[&Sesion], plegado: bool, t: &Tema) -> Option<Div> {
    let hay = plegado && suyas.iter().any(|s| s.state == "attention");
    hay.then(|| div().size(med(8.)).flex_none().rounded_full().bg(t.mal))
}

pub(super) fn ultimo(ruta: &str) -> String {
    let n = Path::new(ruta).file_name();
    n.map_or(ruta.into(), |n| n.to_string_lossy().into_owned())
}
