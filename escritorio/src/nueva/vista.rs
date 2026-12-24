//! El dibujo de la sesión nueva.
use gpui::{
    AnyElement, ClickEvent, Context, FontWeight, InteractiveElement, IntoElement, MouseButton, ParentElement, Render,
    StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder,
};

use super::{Llave, Nueva, OTRO, PAGINA, Vista, subir};
use crate::{
    medida::{self, med},
    piezas::{self, accion, apagable, caja, contexto, fila, grupo, llave, pestana, principal, renglon, vacia},
    tema::Tema,
    ventana::{acercar, cartel, icono, legible},
};

impl Nueva {
    fn pestana(&self, v: Vista, texto: &'static str, cx: &mut Context<Self>) -> AnyElement {
        pestana(texto, self.vista == v, cx.global::<Tema>())
            .on_click(cx.listener(move |n, _, window, cx| {
                n.ver(v, cx);
                let foco = n.buscador.read(cx).foco.clone();
                window.focus(&foco, cx);
            }))
            .into_any_element()
    }

    /// Qué se está viendo en la lista. Está siempre, para que la lista no suba ni baje al cambiar de pestaña.
    fn renglon_contexto(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.global::<Tema>();
        if let Some(c) = &self.carpeta_nueva {
            return contexto(t)
                .gap_3()
                .child(icono("carpeta-nueva", t.acento).size(med(15.)))
                .child(div().flex_1().min_w_0().text_color(t.texto).child(c.clone()))
                .into_any_element();
        }
        match self.vista {
            Vista::EnUso => contexto(t).child(tr!("Carpetas con sesión o usadas hace poco")).into_any_element(),
            Vista::Chats => contexto(t).child(tr!("Conversaciones de todas tus cuentas")).into_any_element(),
            Vista::Explorar => self.migas(cx).into_any_element(),
        }
    }

    /// La ruta de la carpeta que se explora, tramo por tramo: cada uno lleva a esa carpeta.
    fn migas(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let mut tramos = vec![self.lugar.clone()];
        while let Some(m) = subir(tramos.last().expect("empieza con uno")) {
            if tramos.last().is_some_and(|x| x == "~") {
                break;
            }
            tramos.push(m);
        }
        tramos.reverse();
        let t = cx.global::<Tema>();
        let (tinta, encima, ultimo) = (t.texto, t.encima, tramos.len() - 1);
        let es_inicio = self.lugar == self.inicio;
        let mut fila = div()
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .overflow_hidden()
            .text_color(t.apagado);
        for (i, ruta) in tramos.into_iter().enumerate() {
            let nombre = ruta.rsplit('/').next().filter(|n| !n.is_empty()).unwrap_or("/").to_string();
            if i > 0 {
                fila = fila.child(div().flex_none().text_color(t.tenue).child("/"));
            }
            fila = fila.child(
                div()
                    .id(("miga", i))
                    .flex_none()
                    .px_1()
                    .rounded_md()
                    .cursor_pointer()
                    .hover(move |d| d.bg(encima).text_color(tinta))
                    .when(i == ultimo, |d| d.text_color(tinta).font_weight(FontWeight::SEMIBOLD))
                    .child(nombre)
                    .on_click(cx.listener(move |n, _, _, cx| n.entrar(ruta.clone(), cx))),
            );
        }
        contexto(t)
            .child(fila)
            .child(
                accion("carpeta-nueva", "carpeta-nueva", t.apagado, t)
                    .tooltip(cartel(tr!("Crear una carpeta acá")))
                    .on_click(cx.listener(|n, _, window, cx| n.crear_carpeta(window, cx))),
            )
            .child(
                accion("fijar", "fijar", if es_inicio { t.acento } else { t.apagado }, t)
                    .tooltip(cartel(if es_inicio {
                        tr!("Explorar empieza en esta carpeta")
                    } else {
                        tr!("Empezar siempre en esta carpeta")
                    }))
                    .on_click(cx.listener(|n, _, _, cx| n.fijar_inicio(cx))),
            )
    }

    fn filas_carpetas(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let t = cx.global::<Tema>();
        let explorar = self.vista == Vista::Explorar;
        let rutas = self.rutas(cx);
        let filtro = self.filtro(cx).trim().to_string();
        if rutas.is_empty() && explorar && !filtro.is_empty() && !self.existe {
            let titulo = trf!("Crear la carpeta «{filtro}» acá", "Create folder “{filtro}” here");
            let f = fila("crear-escrita", "carpeta-nueva", titulo, String::new(), false, t);
            let f = f.on_click(cx.listener(move |n, _, window, cx| n.confirmar_carpeta(filtro.clone(), window, cx)));
            return vec![f.into_any_element()];
        }
        if rutas.is_empty() {
            return vec![vacia(
                match (explorar, filtro.is_empty()) {
                    (true, true) => tr!("No tiene carpetas adentro. Se puede usar igual: ya está elegida."),
                    (true, false) => tr!("Ninguna carpeta de acá coincide."),
                    (false, true) => tr!("Todavía no hay carpetas recientes. En Explorar se llega a cualquiera."),
                    _ => tr!("Ningún proyecto coincide. En Explorar se llega a cualquier carpeta."),
                },
                t,
            )];
        }
        let filas = rutas.into_iter().enumerate().map(|(i, ruta)| {
            let (madre, nombre) = ruta.rsplit_once('/').unwrap_or(("", &ruta));
            let detalle = if explorar { String::new() } else { madre.to_string() };
            let (r, dentro) = (ruta.clone(), ruta.clone());
            fila(("carpeta", i), "carpeta", nombre.to_string(), detalle, self.carpeta == ruta, t)
                .child(
                    accion(("entrar", i), "derecha", t.apagado, t)
                        .tooltip(cartel(tr!("Ver qué hay adentro")))
                        .on_click(cx.listener(move |n, _, _, cx| {
                            cx.stop_propagation();
                            n.entrar(dentro.clone(), cx);
                        })),
                )
                .on_click(cx.listener(move |n, e: &ClickEvent, _, cx| {
                    // Un clic elige; dos entran, como en cualquier explorador de archivos.
                    if e.click_count() == 2 {
                        n.entrar(r.clone(), cx);
                    } else {
                        n.elegir(r.clone(), cx);
                        cx.notify();
                    }
                }))
                .into_any_element()
        });
        filas.collect()
    }

    fn filas_chats(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let t = cx.global::<Tema>();
        let v = self.chats_visibles(cx);
        if v.is_empty() {
            let buscando = self.chats.is_none();
            return vec![vacia(
                if buscando {
                    tr!("Buscando conversaciones…")
                } else {
                    tr!("No hay conversaciones que coincidan.")
                },
                t,
            )];
        }
        let filas = v.into_iter().enumerate().map(|(i, c)| {
            let cuenta = self.cuentas.iter().find(|x| x.name == c.profile);
            let esta = self.chat.as_ref().is_some_and(|x| x.id == c.id);
            let titulo = if c.title.is_empty() {
                tr!("(sin texto)").to_string()
            } else {
                c.title.replace('\n', " ")
            };
            fila(("chat", i), "charla", titulo, format!("{} · {}", hace(c.at), c.path), esta, t)
                .children(cuenta.map(|c| {
                    div()
                        .flex_none()
                        .text_size(med(12.))
                        .text_color(legible(&c.color, t))
                        .child(c.nombre().to_string())
                }))
                .on_click(cx.listener(move |n, _, _, cx| n.elegir_chat(c.clone(), cx)))
                .into_any_element()
        });
        filas.collect()
    }

    /// Qué se eligió: es lo primero que se lee del lado derecho.
    fn resumen(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let t = cx.global::<Tema>();
        let nombre = self.carpeta.rsplit('/').next().filter(|n| !n.is_empty()).unwrap_or(&self.carpeta);
        let titulo = match &self.chat {
            _ if self.encargo.is_some() => self.encargo.as_ref().map(|e| e.titulo.clone()).unwrap_or_default(),
            Some(c) if !c.title.is_empty() => c.title.replace('\n', " "),
            _ => nombre.to_string(),
        };
        let acento = t.texto;
        let previas = (self.previas > 0 && self.chat.is_none() && self.encargo.is_none()).then(|| {
            let texto = match self.previas {
                1 => tr!("Retomar la conversación que ya tiene").to_string(),
                n if n >= PAGINA => trf!(
                    "Retomar una de sus más de {} conversaciones",
                    "Resume one of its more than {} conversations",
                    PAGINA - 1
                ),
                n => trf!("Retomar una de sus {n} conversaciones", "Resume one of its {n} conversations"),
            };
            div()
                .id("previas")
                .flex_none()
                .cursor_pointer()
                .text_decoration_1()
                .underline()
                .hover(move |d| d.text_color(acento))
                .child(texto)
                .on_click(cx.listener(|n, _, window, cx| {
                    let ruta = n.carpeta.clone();
                    n.ver(Vista::Chats, cx);
                    n.buscador.update(cx, |b, cx| b.poner(ruta, cx));
                    let foco = n.buscador.read(cx).foco.clone();
                    window.focus(&foco, cx);
                    cx.notify();
                }))
        });
        div()
            .flex()
            .flex_col()
            .flex_none()
            .gap_1()
            .pb_3()
            .text_size(med(12.))
            .text_color(t.apagado)
            .child(
                div()
                    .truncate()
                    .text_size(med(16.))
                    .text_color(t.texto)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(titulo),
            )
            .child(div().truncate().child(self.carpeta.clone()))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .h(med(18.)) // reservado: al llegar el dato no se corre lo de abajo
                    .when(!self.existe, |d| {
                        d.child(div().text_color(acercar(t.mal, t)).child(tr!("Esta carpeta todavía no existe")))
                    })
                    .children(self.rama.clone().map(|r| {
                        div()
                            .flex()
                            .min_w_0()
                            .items_center()
                            .gap_1()
                            .child(icono("rama", t.apagado))
                            .child(div().min_w_0().truncate().child(r))
                    }))
                    .children(previas),
            )
    }

    /// Con qué modelo y cuánto piensa.
    fn motor(&self, window: &Window, cx: &mut Context<Self>) -> gpui::Div {
        let claude = !self.es_shell(cx);
        let t = cx.global::<Tema>();
        let otro = self.modelo.read(cx).valor() == OTRO;
        let modelo = div()
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap_2()
            .child(self.modelo.clone())
            .when(otro, |d| d.child(caja(&self.modelo_otro, false, window, cx)));
        let esfuerzo = match (self.con_esfuerzo, self.esfuerzo.read(cx).valor()) {
            (false, _) => tr!("Este modelo no lo regula").to_string(),
            (_, "") if !self.esfuerzo_base.is_empty() => trf!("Por defecto ({})", "Default ({})", self.esfuerzo_base),
            (_, "") => tr!("Por defecto").to_string(),
            (_, v) => crate::modelos::nombre_nivel(v),
        };
        let pensamiento = div()
            .flex()
            .flex_col()
            .flex_none()
            .gap_1()
            .pt_2()
            .pb_1()
            .child(
                div()
                    .flex()
                    .child(div().w(med(120.)).text_color(t.apagado).child(tr!("Pensamiento")))
                    .child(div().px_2().border_1().border_color(gpui::transparent_black()).child(esfuerzo)),
            )
            .child(self.esfuerzo.clone());
        grupo(t)
            .child(renglon(tr!("Modelo"), modelo, claude, t))
            .child(apagable(pensamiento, claude && self.con_esfuerzo))
    }

    /// Siempre los mismos renglones en el mismo lugar. Lo que no va con lo elegido se apaga.
    fn formulario(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let claude = !self.es_shell(cx);
        let motor = self.motor(window, cx);
        let sesion_nueva = self.chat.is_none(); // al retomar, el tipo y la cuenta son los de la conversación
        let guia = match (sesion_nueva, self.con_worktree()) {
            (false, _) => tr!("El de la conversación"),
            (_, true) => tr!("Obligatorio con worktree"),
            _ => tr!("El de la carpeta"),
        };
        self.nombre.update(cx, |c, cx| c.guiar(guia, cx));
        let resumen = self.resumen(cx);
        let t = cx.global::<Tema>();
        let llaves = [
            (
                Llave::Completa,
                piezas::Llave {
                    titulo: tr!("Pantalla completa"),
                    detalle: tr!("Claude maneja el mouse y el scroll. Para copiar: Shift + arrastrar").into(),
                    si: self.completa,
                    activa: claude,
                    color: t.acento,
                },
            ),
            (
                Llave::Permiso,
                piezas::Llave {
                    titulo: tr!("Permiso total"),
                    detalle: tr!("Edita, borra y ejecuta sin preguntar. Solo en carpetas de confianza").into(),
                    si: self.permiso,
                    activa: claude,
                    color: t.mal,
                },
            ),
            (
                Llave::Worktree,
                piezas::Llave {
                    titulo: tr!("Worktree nuevo"),
                    detalle: tr!("Carpeta y rama propias, para dos cosas a la vez. Solo en repos de git").into(),
                    si: self.con_worktree(),
                    activa: self.rama.is_some() && sesion_nueva,
                    color: t.acento,
                },
            ),
        ];
        let llaves = llaves.map(|(l, p)| {
            llave(
                p,
                &self.llaves[l as usize],
                window,
                t,
                cx.listener(move |n, _, _, cx| n.alternar(l, cx)),
            )
        });
        let jira = self.jira_cuenta.clone().map(|c| {
            let varias = c.read(cx).cuantas() > 1;
            let campos = div()
                .flex()
                .flex_1()
                .min_w_0()
                .items_center()
                .gap_2()
                .child(caja(&self.jira, false, window, cx))
                .when(varias, |d| d.child(c));
            grupo(t).child(renglon(tr!("Tarjeta Jira"), campos, true, t))
        });
        div()
            .id("como")
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .track_scroll(&self.rollo_como)
            .px_5()
            .pt_4()
            .border_l_1()
            .border_color(t.linea)
            .child(resumen)
            .child(
                grupo(t)
                    .child(renglon(tr!("Tipo"), self.tipo.clone(), sesion_nueva, t))
                    .child(renglon(tr!("Nombre"), caja(&self.nombre, self.falta_nombre, window, cx), true, t))
                    .child(renglon("Workspace", self.workspace.clone(), true, t))
                    .child(renglon(tr!("Cuenta"), self.cuenta.clone(), sesion_nueva, t)),
            )
            .child(motor.child(renglon(tr!("Arranque"), self.arranque.clone(), claude, t)))
            .child(grupo(t).children(llaves))
            .children(jira)
    }

    /// Lo mismo, con lo que importa al abrir una sesión para algo: dónde, con qué cuenta y qué se le dice.
    fn formulario_encargo(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        self.nombre.update(cx, |c, cx| c.guiar(tr!("El de la carpeta"), cx));
        let resumen = self.resumen(cx);
        let motor = self.motor(window, cx);
        let crea = self.con_rama_nueva(cx);
        let t = cx.global::<Tema>();
        let como = match self.tarjeta() {
            None => motor,
            Some(_) => grupo(t)
                .child(renglon(tr!("Rama"), self.ramas.clone(), self.ramas.read(cx).cuantas() > 1, t))
                .child(renglon(tr!("Nombre"), caja(&self.rama_nueva, false, window, cx), crea, t))
                .child(renglon(tr!("Sale de"), caja(&self.base, false, window, cx), crea, t))
                .when(self.sucia, |d| {
                    let aviso = tr!("Hay cambios sin commitear en esta carpeta: para crear una rama, guardalos antes.");
                    d.child(div().pb_1().text_size(med(12.)).text_color(acercar(t.aviso, t)).child(aviso))
                }),
        };
        let borde = if self.mensaje.read(cx).foco.is_focused(window) {
            t.acento
        } else {
            t.linea
        };
        let foco = self.mensaje.read(cx).foco.clone();
        div()
            .id("como")
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .track_scroll(&self.rollo_como)
            .px_5()
            .pt_4()
            .border_l_1()
            .border_color(t.linea)
            .child(resumen)
            .child(
                grupo(t)
                    .child(renglon(tr!("Sesión"), caja(&self.nombre, false, window, cx), true, t))
                    .child(renglon("Workspace", self.workspace.clone(), true, t))
                    .child(renglon(tr!("Cuenta"), self.cuenta.clone(), true, t)),
            )
            .child(como)
            .child(
                grupo(t)
                    .gap_2()
                    .pb_5()
                    .child(div().text_color(t.apagado).child(tr!("Primer mensaje")))
                    .child(
                        div()
                            .min_h(med(200.))
                            .px_3()
                            .py_2()
                            .rounded_md()
                            .border_1()
                            .border_color(borde)
                            .on_mouse_down(MouseButton::Left, move |_, window, cx| window.focus(&foco, cx))
                            .child(self.mensaje.clone()),
                    ),
            )
    }
}

/// `at` viene en segundos Unix.
fn hace(at: i64) -> String {
    let ahora = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    match (ahora - at).max(0) {
        s if s < 60 => tr!("recién").into(),
        s if s < 3600 => trf!("hace {} min", "{} min ago", s / 60),
        s if s < 86400 => trf!("hace {} h", "{} h ago", s / 3600),
        s if s < 172_800 => tr!("ayer").into(),
        s => trf!("hace {} días", "{} days ago", s / 86400),
    }
}

impl Render for Nueva {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let pestanas: Vec<AnyElement> = self
            .vistas()
            .iter()
            .map(|v| {
                let texto = match v {
                    Vista::EnUso => tr!("Recientes"),
                    Vista::Explorar => tr!("Explorar"),
                    Vista::Chats => tr!("Retomar"),
                };
                self.pestana(*v, texto, cx)
            })
            .collect();
        let contexto = self.renglon_contexto(cx);
        let filas = match self.vista {
            Vista::Chats => self.filas_chats(cx),
            _ => self.filas_carpetas(cx),
        };
        let como = match self.encargo {
            Some(_) => self.formulario_encargo(window, cx).into_any_element(),
            None => self.formulario(window, cx).into_any_element(),
        };
        let ventana = medida::ventana(window);
        let t = cx.global::<Tema>();
        let boton = principal(
            "abrir",
            if self.creando { tr!("Abriendo…") } else { tr!("Abrir sesión") },
            self.creando,
            t,
        )
        .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
        .on_click(cx.listener(|n, _, window, cx| n.crear(window, cx)));
        let ayuda = tr!("Flechas: recorrer la lista  ·  Ctrl+Tab: cambiar de pestaña  ·  Tab: opciones");
        let pie = piezas::pie(ayuda, self.error.clone(), acercar(t.mal, t), boton, t);
        let buscador = div()
            .flex()
            .flex_none()
            .items_center()
            .gap_3()
            .h(med(54.))
            .px_5()
            .text_size(med(16.))
            .child(icono("buscar", t.apagado).size(med(17.)))
            .child(div().flex_1().min_w_0().child(self.buscador.clone()));
        let lista = div()
            .id("donde")
            .flex_1()
            .min_h_0()
            .px_2()
            .pb_2()
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .track_scroll(&self.rollo)
            .children(filas);
        let donde = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .child(buscador)
            .child(
                div()
                    .flex()
                    .flex_none()
                    .gap_5()
                    .h(med(34.))
                    .px_5()
                    .border_b_1()
                    .border_color(t.linea)
                    .children(pestanas),
            )
            .child(contexto)
            .child(lista);
        div()
            .id("nueva")
            .w(med((ventana.width - 48.).min(1160.)))
            .h(med((ventana.height - 96.).min(760.)))
            .flex()
            .flex_col()
            .rounded_lg()
            .overflow_hidden()
            .bg(t.flota)
            .border_1()
            .border_color(t.linea_flota)
            .shadow_lg()
            .text_size(med(13.))
            .on_key_down(cx.listener(Self::tecla))
            .child(div().flex().flex_1().min_h_0().child(donde).child(como))
            .child(pie)
    }
}
