//! Lo que va arriba de la terminal (pestañas y cabecera de la sesión) y la terminal de abajo.
use super::*;
use crate::piezas::{accion, barra, dato, segmento};
use crate::{
    jira::Tarjeta,
    medida::{self, med},
};

/// El modelo y cuánto del contexto lleva usado la conversación.
fn contexto_usado(s: &Sesion, t: &Tema) -> Option<Stateful<Div>> {
    s.status.as_ref().map(|l| {
        div()
            .id("contexto")
            .flex()
            .flex_none()
            .items_center()
            .gap_2()
            .text_size(med(12.))
            .text_color(t.apagado)
            .child(l.model.clone())
            .children(l.context.map(|c| {
                let tinta = if c >= 70. { crate::piezas::nivel(c, t) } else { t.apagado };
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(barra(c, tinta, t).w(med(44.)))
                    .child(div().w(med(32.)).child(format!("{c:.0}%")))
            }))
            .tooltip(cartel(tr!("Modelo y cuánto del contexto lleva usado la conversación")))
    })
}

/// Lo que se hace con una sesión y su carpeta, además de mirarla.
fn acciones_de(s: &Sesion, cx: &Context<Ventana>) -> Div {
    let t = cx.global::<Tema>();
    let boton = |id: &'static str, ic: &'static str, texto: &'static str| accion(id, ic, t.apagado, t).tooltip(cartel(texto));
    let raya = || div().w(med(1.)).h(med(16.)).mx_1().flex_none().bg(t.linea);
    let sin_charla = s.kind != "claude" || s.claude_session.is_empty();
    let [i_bif, i_rei]: [String; 2] = std::array::from_fn(|_| s.id.clone());
    let [c_code, c_dir, c_chat]: [String; 3] = std::array::from_fn(|_| s.cwd.clone());

    div()
        .flex()
        .items_center()
        .gap_1()
        .child(
            boton("b-chats", "reloj", tr!("Conversaciones de esta carpeta"))
                .on_click(cx.listener(move |v, _, window, cx| v.retomar_en(&c_chat, window, cx))),
        )
        .child(
            boton("b-code", "vscode", tr!("Abrir en VS Code")).on_click(cx.listener(move |v, _, _, cx| v.abrir_en("vscode", &c_code, cx))),
        )
        .child(
            boton("b-dir", "carpeta", tr!("Abrir la carpeta")).on_click(cx.listener(move |v, _, _, cx| v.abrir_en("folder", &c_dir, cx))),
        )
        .child(raya())
        .child(
            boton("b-bif", "bifurcar", tr!("Bifurcar: sigue la conversación en otra sesión")).map(|d| {
                if sin_charla {
                    d.opacity(0.35).cursor_default()
                } else {
                    d.on_click(cx.listener(move |v, _, window, cx| v.bifurcar(&i_bif, window, cx)))
                }
            }),
        )
        .child(
            boton("b-rei", "reiniciar", tr!("Reiniciar (retoma la conversación)"))
                .on_click(cx.listener(move |v, _, window, cx| v.reiniciar(&i_rei, window, cx))),
        )
}

impl Ventana {
    /// Las sesiones en uso y la que se mira. Con la lista en «Activas», las de todos los workspaces; si no, las del actual.
    pub(super) fn pestanas(&self) -> Vec<&Sesion> {
        let ws = self.sesion().map(|s| s.workspace.as_str());
        let todas = self.acomodo.filtro == "activas";
        let va = |s: &&Sesion| self.elegida.as_ref() == Some(&s.id) || (s.activa() && (todas || Some(s.workspace.as_str()) == ws));
        self.estado.sessions.iter().filter(va).collect()
    }

    /// Está siempre y mide siempre lo mismo: si apareciera y desapareciera, la terminal cambiaría de tamaño con cada sesión.
    pub(super) fn tira(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let grilla = self.boton_grilla(cx);
        let consumo: Vec<_> = self.boton_version(cx).into_iter().chain(self.botones_consumo(cx)).collect();
        let t = cx.global::<Tema>();
        let varias = self.acomodo.filtro == "activas";
        let pestanas = self.pestanas().into_iter().map(|s| self.pestana_de(s, varias, cx));
        let lista = div()
            .id("pestanas")
            .flex()
            .min_w_0()
            .items_center()
            .gap_1()
            .overflow_x_scroll()
            .track_scroll(&self.rollo)
            .children(pestanas);
        let ws = self.sesion().map(|s| s.workspace.clone());
        div()
            .h(med(40.))
            .flex_none()
            .flex()
            .items_center()
            .gap_1()
            .px_2()
            .bg(t.barra)
            .border_b_1()
            .border_color(t.linea)
            .child(
                accion("b-panel", "panel", t.apagado, t)
                    .tooltip(cartel(tr!("Mostrar u ocultar la lista (Ctrl+Shift+B)")))
                    .on_click(cx.listener(|v, _, _, cx| v.alternar_panel(cx))),
            )
            .children(self.de_que_pc(t))
            .child(lista)
            .child(
                accion("b-mas", "mas", t.apagado, t)
                    .tooltip(cartel(tr!("Nueva sesión en este workspace")))
                    .on_click(cx.listener(move |v, _, window, cx| v.abrir_nueva(ws.clone(), window, cx))),
            )
            .child(div().flex_1())
            .children(consumo)
            .child(grilla)
            .child(
                accion("b-lateral", "lateral", t.apagado, t)
                    .when(self.con_derecho(window), |d| d.bg(t.elegido))
                    .when(!self.en_sesion(), |d| d.opacity(0.35).cursor_default())
                    .tooltip(cartel(tr!("Git, archivos, notas y tareas (Ctrl+Shift+E)")))
                    .on_click(cx.listener(|v, _, window, cx| v.alternar_derecho(window, cx))),
            )
    }

    fn pestana_de(&self, s: &Sesion, varias: bool, cx: &Context<Self>) -> Stateful<Div> {
        let t = cx.global::<Tema>();
        let elegida = self.en_sesion() && self.elegida.as_ref() == Some(&s.id);
        let (id, menu, medio, x) = (s.id.clone(), s.id.clone(), s.id.clone(), s.id.clone());
        let ws = self.estado.workspaces.iter().find(|w| varias && w.id == s.workspace);
        let grupo = SharedString::from(format!("gt-{}", s.id));
        let (encima, elegido) = (t.encima, t.elegido);
        div()
            .id(SharedString::from(format!("t-{}", s.id)))
            .group(grupo.clone())
            .flex()
            .flex_none()
            .items_center()
            .gap_2()
            .h(med(30.))
            .max_w(med(220.))
            .pl_3()
            .pr_1()
            .rounded_md()
            .cursor_pointer()
            .map(|d| {
                if elegida {
                    d.bg(elegido)
                } else {
                    d.text_color(t.apagado).hover(move |d| d.bg(encima))
                }
            })
            .children(ws.map(|w| div().size(med(8.)).flex_none().rounded(med(2.)).bg(color(&w.color, t.acento))))
            .child(marca(s, t))
            .child(div().min_w_0().truncate().child(s.titulo()))
            .child(
                accion("x", "cerrar", t.apagado, t)
                    .size(med(20.))
                    .when(!elegida, |d| d.opacity(0.).group_hover(grupo, |d| d.opacity(1.)))
                    .tooltip(cartel(tr!("Cerrar la sesión")))
                    .on_click(cx.listener(move |v, _, window, cx| {
                        cx.stop_propagation();
                        v.cerrar_sesion(&x, window, cx);
                    })),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |v, e: &gpui::MouseDownEvent, window, cx| v.menu_sesion(&menu, e.position, window, cx)),
            )
            .on_mouse_down(
                MouseButton::Middle,
                cx.listener(move |v, _, window, cx| v.cerrar_sesion(&medio, window, cx)),
            )
            .on_click(cx.listener(move |v, _, window, cx| v.elegir(id.clone(), window, cx)))
    }

    /// Lo que queda entre la lista y el panel de la derecha.
    pub(super) fn ancho_medio(&self, window: &Window) -> f32 {
        let lista = if self.acomodo.oculto || self.solo { 0. } else { self.acomodo.ancho };
        let al_lado = self.con_derecho(window) && self.cabe_derecho(window);
        let lateral = if al_lado { self.acomodo.ancho_derecho } else { 0. };
        medida::ventana(window).width - lista - lateral
    }

    /// Qué sesión es y dónde trabaja. Con poco lugar quedan solo el nombre y la cuenta.
    fn datos_sesion(&self, s: &Sesion, medio: bool, amplio: bool, cx: &Context<Self>) -> Div {
        let t = cx.global::<Tema>();
        let (i_nom, ruta) = (s.id.clone(), s.cwd.clone());
        let git = s.git.as_ref().filter(|_| medio).map(|g| {
            let rama = if g.branch.is_empty() {
                tr!("sin rama").to_string()
            } else {
                g.branch.clone()
            };
            dato(if g.worktree { "worktree" } else { "rama" }, rama, t)
                .min_w_0()
                .max_w(med(260.))
        });
        div()
            .flex()
            .flex_1()
            .min_w_0()
            .overflow_hidden() // lo que no entra no se mete debajo de los modos
            .items_center()
            .gap_3()
            .child(marca(s, t))
            .child(
                div()
                    .id("h-nombre")
                    .min_w(med(110.)) // cede lugar, para que la clave de la tarjeta se lea entera
                    .max_w(med(if medio { 260. } else { 140. }))
                    .truncate()
                    .text_size(med(14.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(s.titulo())
                    .on_click(cx.listener(move |v, e: &gpui::ClickEvent, window, cx| {
                        if e.click_count() == 2 {
                            v.renombrar(&i_nom, window, cx);
                        }
                    })),
            )
            .children(self.cuenta(s, t))
            .when(s.skip_permissions, |d| {
                let e = div().id("h-escudo").flex_none().child(icono("escudo", t.aviso).size(med(15.)));
                d.child(e.tooltip(cartel(tr!("Permiso total: claude no pregunta antes de actuar"))))
            })
            .children(s.jira.as_ref().filter(|_| medio).map(|j| {
                let (cuenta, clave, tinta) = (j.account.clone(), j.key.clone(), t.texto);
                dato("tarjeta", j.key.clone(), t)
                    .id("h-tarjeta")
                    .flex_none()
                    .cursor_pointer()
                    .hover(move |d| d.text_color(tinta))
                    .tooltip(cartel(tr!("Ver la tarjeta de Jira")))
                    .on_click(cx.listener(move |v, _, window, cx| {
                        let x = Tarjeta {
                            key: clave.clone(),
                            ..Default::default()
                        };
                        v.ver_tarjeta(&cuenta, x, window, cx);
                    }))
            }))
            .children(git)
            .when(amplio, |d| {
                d.child(
                    dato("carpeta", corta(&s.cwd), t)
                        .id("h-ruta")
                        .min_w_0()
                        // La ruta cede antes que la rama: de una rama cortada no queda nada que leer.
                        .map(|mut d| {
                            d.style().flex_shrink = Some(50.);
                            d
                        })
                        .cursor_pointer()
                        .hover(|d| d.text_color(t.texto))
                        .tooltip(cartel(tr!("Copiar la ruta")))
                        .on_click(cx.listener(move |v, _, _, cx| {
                            crate::portapapeles::copiar(ruta.clone(), cx);
                            v.contar(tr!("Ruta copiada"), cx);
                        })),
                )
            })
    }

    pub(super) fn cabecera(&self, s: &Sesion, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let lugar = self.ancho_medio(window);
        let modos = (lugar > 480.).then(|| self.modos(s, cx));
        let t = cx.global::<Tema>();
        let (medio, amplio) = (lugar > 620., lugar > 900.);
        let con_abajo = self.abajo_vista.contains(&s.id);
        let boton = |id: &'static str, ic: &'static str, texto: &'static str| accion(id, ic, t.apagado, t).tooltip(cartel(texto));
        let [i_cer, i_men, i_pts]: [String; 3] = std::array::from_fn(|_| s.id.clone());

        let contexto = amplio.then(|| contexto_usado(s, t)).flatten();
        let datos = self.datos_sesion(s, medio, amplio, cx);
        let abajo = boton("b-abajo", "terminal", tr!("Terminal en esta carpeta (Ctrl+Shift+J)"))
            .when(con_abajo, |d| d.bg(t.elegido))
            .on_click(cx.listener(|v, _, window, cx| v.alternar_abajo(window, cx)));
        // En el chat el micrófono está en la caja donde se escribe.
        let dictar = (!s.en_chat()).then(|| {
            boton("b-dictar", "microfono", tr!("Dictar en esta sesión (Ctrl+Shift+M)"))
                .when(self.dictando(), |d| d.bg(t.elegido))
                .on_click(cx.listener(|v, _, window, cx| v.alternar_dictado(window, cx)))
        });
        let foco = boton(
            "b-solo",
            if self.solo { "desfoco" } else { "foco" },
            tr!("Modo foco: solo esta sesión (Ctrl+Shift+F)"),
        )
        .when(self.solo, |d| d.bg(t.elegido))
        .on_click(cx.listener(|v, _, _, cx| {
            v.solo = !v.solo;
            cx.notify();
        }));
        let otros = medio.then(|| acciones_de(s, cx));
        div()
            .id("cabecera")
            .h(med(44.))
            .flex_none()
            .flex()
            .items_center()
            .gap_3()
            .pl_4()
            .pr_2()
            .border_b_1()
            .border_color(t.linea)
            .child(datos)
            .children(contexto)
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap_1()
                    .children(modos)
                    .children(dictar)
                    .child(abajo)
                    .child(foco)
                    .children(otros)
                    .child(
                        boton("b-cer", "cerrar", tr!("Cerrar la sesión"))
                            .on_click(cx.listener(move |v, _, window, cx| v.cerrar_sesion(&i_cer, window, cx))),
                    )
                    .child(
                        boton("b-pts", "puntos", tr!("Más opciones")).on_click(
                            cx.listener(move |v, e: &gpui::ClickEvent, window, cx| v.menu_sesion(&i_pts, e.position(), window, cx)),
                        ),
                    ),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |v, e: &gpui::MouseDownEvent, window, cx| v.menu_sesion(&i_men, e.position, window, cx)),
            )
    }

    /// Cómo se ve la sesión. Siempre en el mismo lugar: donde no se puede cambiar queda apagado.
    fn modos(&self, s: &Sesion, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let t = cx.global::<Tema>();
        let en_chat = s.en_chat();
        let cambia = s.kind == "claude" && s.state != "working";
        let motivo = match (s.kind.as_str(), cambia) {
            ("claude", true) => tr!("La misma conversación, como terminal o como chat"),
            ("claude", false) => tr!("Se puede cambiar cuando Claude termine"),
            _ => tr!("Esta sesión es solo una terminal"),
        };
        let uno = |texto: &'static str, modo: &'static str, activo: bool| {
            let id = s.id.clone();
            segmento(texto, texto, 0, activo, t).when(cambia && !activo, |d| {
                d.on_click(cx.listener(move |v, _, window, cx| v.cambiar_modo(&id, modo, window, cx)))
            })
        };
        let dos = div()
            .flex()
            .w(med(140.))
            .h(med(28.))
            .p(med(2.))
            .rounded_md()
            .bg(t.encima)
            .child(uno("Terminal", "terminal", !en_chat))
            .child(uno("Chat", "chat", en_chat));
        let dos = dos.when(!cambia, |d| d.opacity(0.5));
        div().id("modos").flex_none().mr_2().child(dos).tooltip(cartel(motivo))
    }

    pub(super) fn panel_abajo(&self, s: &Sesion, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let term = self.abajo.get(&s.id).filter(|_| self.abajo_vista.contains(&s.id))?.clone();
        let t = cx.global::<Tema>();
        let (acento, carpeta) = (t.acento, s.cwd.clone());
        let borde = div()
            .id("borde-abajo")
            .absolute()
            .top(med(-3.))
            .left_0()
            .w_full()
            .h(med(6.))
            .cursor_row_resize()
            .hover(move |d| d.bg(acento.opacity(0.5)))
            .on_drag(BordeAbajo, |_, _, _, cx| cx.new(|_| Empty))
            .on_click(cx.listener(|v, e: &gpui::ClickEvent, _, cx| {
                if e.click_count() == 2 {
                    v.acomodo.alto = ALTO;
                    v.acomodo.guardar();
                    cx.notify();
                }
            }));
        let titulo = div()
            .flex()
            .flex_none()
            .items_center()
            .gap_1()
            .h(med(34.))
            .pl_4()
            .pr_2()
            .child(dato("terminal", corta(&s.cwd), t).flex_1().min_w_0())
            .child(
                accion("a-fuera", "afuera", t.apagado, t)
                    .tooltip(cartel(tr!("Abrir en tu terminal, en otra ventana")))
                    .on_click(cx.listener(move |v, _, _, cx| v.abrir_terminal(carpeta.clone(), cx))),
            )
            .child(
                accion("a-ocultar", "abajo", t.apagado, t)
                    .tooltip(cartel(tr!("Ocultar: lo que corre sigue (Ctrl+Shift+J)")))
                    .on_click(cx.listener(|v, _, window, cx| v.alternar_abajo(window, cx))),
            )
            .child(
                accion("a-terminar", "cerrar", t.apagado, t)
                    .tooltip(cartel(tr!("Terminar esta terminal")))
                    .on_click(cx.listener(|v, _, window, cx| {
                        if let Some(id) = v.elegida.clone() {
                            v.terminar_abajo(&id, window, cx);
                        }
                    })),
            );
        let alto = self.acomodo.alto.min(tope_abajo(window));
        Some(
            div()
                .relative()
                .flex()
                .flex_col()
                .flex_none()
                .h(med(alto))
                .border_t_1()
                .border_color(t.linea)
                .child(titulo)
                .child(div().flex_1().min_h_0().child(term))
                .child(borde)
                .into_any_element(),
        )
    }
}
