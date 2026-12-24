//! La caja donde se escribe: el texto, las imágenes que van con él, el buscador de comandos «/» y el pie con los ajustes.
use std::{path::PathBuf, sync::Arc};

use gpui::{
    AnyElement, ClipboardEntry, ClipboardItem, Context, Div, Entity, FontWeight, Image, ImageFormat, InteractiveElement, IntoElement,
    MouseButton, ObjectFit, ParentElement, PathPromptOptions, ScrollHandle, SharedString, Stateful, StatefulInteractiveElement, Styled,
    StyledImage, Window, div, img, prelude::FluentBuilder,
};
use serde::Deserialize;

use super::{Chat, Conexion, Dictar, Suceso, capas::Capa, dibujo::columna};
use crate::{
    escrito::editor::{self, Editor},
    medida::med,
    piezas,
    tema::Tema,
    ventana::{cartel, icono},
    voz::{Turno, Voz, barras, onda},
};

const COMANDOS: usize = 60;

/// Una imagen que va a salir con el próximo mensaje.
pub struct Adjunto {
    pub nombre: String, // el que le puso el servidor
    pub n: usize,       // el de su marca en el texto
    pub imagen: Arc<Image>,
}

#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct Comando {
    name: String,
    description: String,
    origin: String,
    args: String,
}

/// El buscador que aparece al escribir «/».
#[derive(Default)]
pub struct Barra {
    comandos: Option<Vec<Comando>>,
    error: Option<SharedString>,
    pidiendo: bool,
    marcada: usize,
    cerrada_en: Option<String>, // Esc la cierra hasta que cambie el texto
    rollo: ScrollHandle,
    pub subiendo: usize, // imágenes en camino
}

#[derive(Deserialize)]
struct Subida {
    path: String,
}

/// Con qué se busca, si el texto es un comando a medio escribir.
fn filtro(texto: &str) -> Option<String> {
    let f = texto.strip_prefix('/')?;
    (!f.contains(char::is_whitespace)).then(|| f.to_lowercase())
}

/// Primero los que empiezan así, después los que lo contienen y, desde 3 letras, los que lo dicen en la descripción: con menos,
/// casi todas coinciden.
fn buscar<'a>(todos: &'a [Comando], f: &str) -> Vec<&'a Comando> {
    let puesto = |c: &Comando| {
        let n = c.name.to_lowercase();
        match () {
            _ if n.starts_with(f) => Some(0),
            _ if n.contains(f) => Some(1),
            _ if f.chars().count() >= 3 && c.description.to_lowercase().contains(f) => Some(2),
            _ => None,
        }
    };
    let mut v: Vec<_> = todos.iter().filter_map(|c| Some((puesto(c)?, c))).collect();
    v.sort_by(|a, b| (a.0, &a.1.name).cmp(&(b.0, &b.1.name)));
    v.into_iter().map(|x| x.1).take(COMANDOS).collect()
}

/// Las imágenes que claude sabe mirar.
fn formato(ruta: &std::path::Path) -> Option<ImageFormat> {
    use ImageFormat::*;
    crate::visor::formato(ruta.to_str()?).filter(|f| matches!(f, Png | Jpeg | Gif | Webp))
}

/// El botón de la derecha de la caja.
fn redondo(id: &'static str, ic: &'static str, ayuda: &'static str, puede: bool, t: &Tema) -> Stateful<Div> {
    let blanco = crate::tema::tinta_sobre(t.acento);
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(med(30.))
        .rounded_full()
        .bg(if puede { t.acento } else { t.linea })
        .child(icono(ic, if puede { blanco } else { t.apagado }).size(med(16.)))
        .tooltip(cartel(ayuda))
        .when(puede, |d| d.cursor_pointer().hover(|d| d.opacity(0.9)))
}

impl Chat {
    // ---------------------------------------------------------------- texto y comandos

    pub(super) fn del_editor(&mut self, _: Entity<Editor>, e: &editor::Suceso, cx: &mut Context<Self>) {
        match e {
            editor::Suceso::Cambio => {
                self.barra.marcada = 0;
                self.guardar_borrador(cx);
                let abierta = self.barra_abierta(cx);
                if !abierta {
                    self.barra.error = None;
                } else if self.barra.comandos.is_none() && self.barra.error.is_none() {
                    self.pedir_comandos(cx);
                }
                cx.notify();
            }
            editor::Suceso::Pegado(item) => self.pegado(item.clone(), cx),
        }
    }

    pub(super) fn barra_abierta(&self, cx: &gpui::App) -> bool {
        let t = self.editor.read(cx).texto();
        filtro(t).is_some() && self.barra.cerrada_en.as_deref() != Some(t)
    }

    fn pedir_comandos(&mut self, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.barra.pidiendo, true) {
            return;
        }
        let (s, ruta) = (self.serv.clone(), self.ruta("convo/commands"));
        let t = cx.background_executor().spawn(async move { s.leer::<Vec<Comando>>(&ruta) });
        cx.spawn(async move |this, cx| {
            let r = t.await;
            this.update(cx, |c, cx| {
                c.barra.pidiendo = false;
                match r {
                    Ok(v) => c.barra.comandos = Some(v),
                    Err(e) => c.barra.error = Some(format!("{e:#}").into()),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn encontrados(&self, cx: &gpui::App) -> Vec<&Comando> {
        let todos = self.barra.comandos.as_deref().unwrap_or_default();
        filtro(self.editor.read(cx).texto()).map_or(vec![], |f| buscar(todos, &f))
    }

    pub(super) fn tecla_barra(&mut self, k: &str, shift: bool, cx: &mut Context<Self>) -> bool {
        let n = self.encontrados(cx).len();
        match k {
            "escape" => self.barra.cerrada_en = Some(self.editor.read(cx).texto().to_string()),
            _ if n == 0 => return false,
            "down" => self.barra.marcada = (self.barra.marcada + 1) % n,
            "up" => self.barra.marcada = (self.barra.marcada + n - 1) % n,
            "tab" => self.poner_comando(self.barra.marcada, cx),
            "enter" if !shift => self.poner_comando(self.barra.marcada, cx),
            _ => return false,
        }
        self.barra.rollo.scroll_to_item(self.barra.marcada);
        true
    }

    fn poner_comando(&mut self, i: usize, cx: &mut Context<Self>) {
        let Some(n) = self.encontrados(cx).get(i).map(|c| c.name.clone()) else {
            return;
        };
        self.editor.update(cx, |e, cx| e.poner(format!("/{n} "), cx));
    }

    // ---------------------------------------------------------------- imágenes y archivos

    fn pegado(&mut self, item: ClipboardItem, cx: &mut Context<Self>) {
        for e in item.into_entries() {
            match e {
                ClipboardEntry::Image(i) => self.subir(i, cx),
                ClipboardEntry::ExternalPaths(p) => self.soltar(p.paths().to_vec(), cx),
                _ => {}
            }
        }
    }

    /// Una imagen se adjunta; de cualquier otro archivo queda la ruta en el texto, y claude lo lee de ahí.
    pub(super) fn soltar(&mut self, rutas: Vec<PathBuf>, cx: &mut Context<Self>) {
        let (imagenes, otros): (Vec<_>, Vec<_>) = rutas.into_iter().partition(|r| formato(r).is_some());
        if !otros.is_empty() {
            let con = |r: &PathBuf| {
                let r = r.to_string_lossy();
                if r.contains(char::is_whitespace) {
                    format!("\"{r}\"")
                } else {
                    r.into_owned()
                }
            };
            let texto = otros.iter().map(con).collect::<Vec<_>>().join(" ") + " ";
            self.editor.update(cx, |e, cx| e.insertar(&texto, cx));
        }
        for r in imagenes {
            let Some(f) = formato(&r) else { continue };
            let t = cx.background_executor().spawn(async move { std::fs::read(r) });
            self.barra.subiendo += 1;
            cx.spawn(async move |this, cx| {
                let bytes = t.await;
                this.update(cx, |c, cx| {
                    c.barra.subiendo -= 1;
                    match bytes {
                        Ok(b) => c.subir(Image::from_bytes(f, b), cx),
                        Err(e) => c.fallo(trf!("No se pudo leer la imagen: {e}", "Couldn't read the image: {e}"), cx),
                    }
                })
                .ok();
            })
            .detach();
        }
        cx.notify();
    }

    fn subir(&mut self, i: Image, cx: &mut Context<Self>) {
        let (s, ruta, imagen) = (self.serv.clone(), self.ruta("image"), Arc::new(i));
        let van = imagen.clone();
        let t = cx
            .background_executor()
            .spawn(async move { s.subir::<Subida>(&ruta, van.format.mime_type(), &van.bytes) });
        self.barra.subiendo += 1;
        self.error = None;
        cx.spawn(async move |this, cx| {
            let r = t.await;
            this.update(cx, |c, cx| {
                c.barra.subiendo -= 1;
                match r {
                    Ok(r) => {
                        c.numero += 1;
                        let (n, nombre) = (c.numero, r.path.rsplit(['/', '\\']).next().unwrap_or_default().to_string());
                        c.imagenes.insert(nombre.clone(), Some(imagen.clone())); // ya está acá: al mandarla no hay que bajarla
                        c.adjuntos.push(Adjunto { nombre, n, imagen });
                        c.editor
                            .update(cx, |e, cx| e.insertar(&trf!("[Imagen #{n}] ", "[Image #{n}] "), cx));
                    }
                    Err(e) => c.fallo(trf!("No se pudo guardar la imagen: {e:#}", "Couldn't save the image: {e:#}"), cx),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn quitar(&mut self, n: usize, cx: &mut Context<Self>) {
        self.adjuntos.retain(|a| a.n != n);
        let marca = trf!("[Imagen #{n}]", "[Image #{n}]");
        self.editor.update(cx, |e, cx| {
            let t = e.texto().replace(&format!("{marca} "), "").replace(&marca, "");
            e.poner(t, cx);
        });
        cx.notify();
    }

    fn elegir_imagenes(&mut self, cx: &mut Context<Self>) {
        let r = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some(tr!("Adjuntar").into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(rutas))) = r.await {
                this.update(cx, |c, cx| c.soltar(rutas, cx)).ok();
            }
        })
        .detach();
    }

    /// La imagen de un mensaje ya mandado. La primera vez la pide; mientras tanto no hay nada que mostrar.
    pub(super) fn miniatura(&mut self, nombre: &str, cx: &mut Context<Self>) -> Option<Arc<Image>> {
        if nombre.is_empty() {
            return None;
        }
        if let Some(x) = self.imagenes.get(nombre) {
            return x.clone();
        }
        self.imagenes.insert(nombre.to_string(), None);
        let f = formato(nombre.as_ref())?;
        let (s, ruta, nombre) = (self.serv.clone(), self.ruta(&format!("pegado/{nombre}")), nombre.to_string());
        let t = cx.background_executor().spawn(async move { s.bajar(&ruta, &[]) });
        cx.spawn(async move |this, cx| {
            if let Ok(b) = t.await {
                this.update(cx, |c, cx| {
                    c.imagenes.insert(nombre, Some(Arc::new(Image::from_bytes(f, b))));
                    c.lista.remeasure();
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
        None
    }

    /// Una imagen a pantalla completa. Se cierra con un clic o con Esc.
    pub(super) fn agrandada(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let i = self.grande.clone()?;
        let velo = div()
            .id("grande")
            .occlude()
            .absolute()
            .inset_0()
            .p_6()
            .bg(gpui::black().opacity(0.8));
        Some(
            velo.on_click(cx.listener(|c, _, _, cx| {
                c.grande = None;
                cx.notify();
            }))
            .child(img(gpui::ImageSource::Image(i)).size_full().object_fit(ObjectFit::ScaleDown)),
        )
    }

    // ---------------------------------------------------------------- dibujo

    pub(super) fn caja(&mut self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let barra = self.barra_abierta(cx).then(|| self.lista_barra(cx));
        let pie = match &self.voz {
            Some(Voz::Conversando(x)) => self.pie_conversando(x, cx),
            Some(v) => self.pie_dictando(v, cx),
            None => self.pie(cx),
        };
        let con_foco = self.editor.read(cx).foco.is_focused(window);
        let t = cx.global::<Tema>();
        let avisos = self.avisos(t);
        let adjuntos = self.adjuntos.iter().map(|a| {
            let n = a.n;
            div()
                .relative()
                .child(
                    img(gpui::ImageSource::Image(a.imagen.clone()))
                        .size(med(64.))
                        .object_fit(ObjectFit::Cover)
                        .rounded_md(),
                )
                .child(
                    div()
                        .absolute()
                        .left_1()
                        .bottom_1()
                        .px_1()
                        .rounded_sm()
                        .bg(t.panel)
                        .text_size(med(11.))
                        .child(format!("#{n}")),
                )
                .child(
                    div().absolute().top(med(-8.)).right(med(-8.)).child(
                        piezas::accion_flotante(("quitar", n), "cerrar", t.texto, t)
                            .size(med(20.))
                            .rounded_full()
                            .border_1()
                            .border_color(t.linea_flota)
                            .tooltip(cartel(tr!("Quitar la imagen")))
                            .on_click(cx.listener(move |c, _, _, cx| c.quitar(n, cx))),
                    ),
                )
        });
        let caja = div()
            .relative()
            .flex()
            .flex_col()
            .gap_2()
            .px_3()
            .pt_3()
            .pb_2()
            .rounded_xl()
            .border_1()
            .border_color(if con_foco { t.acento } else { t.linea })
            .when(!self.adjuntos.is_empty(), |d| {
                d.child(div().flex().flex_wrap().gap_3().pt_1().children(adjuntos))
            })
            .child(div().px_1().text_size(med(14.)).line_height(med(21.)).child(self.editor.clone()))
            .child(pie)
            .children(barra);
        columna(cx).flex_none().pb_4().children(avisos).child(caja)
    }

    fn avisos(&self, t: &Tema) -> Vec<AnyElement> {
        let conexion = match self.conexion {
            Conexion::Cargando if self.estado.mensajes.is_empty() => Some(tr!("Cargando la conversación…")),
            Conexion::Reconectando => Some(tr!("Se perdió la conexión. Reconectando…")),
            _ => None,
        };
        let subiendo = (self.barra.subiendo > 0).then_some(tr!("Guardando la imagen…"));
        let nota = [conexion, subiendo]
            .into_iter()
            .flatten()
            .map(SharedString::from)
            .chain(self.nota.clone());
        let uno = |s: SharedString, c| div().px_1().pb_2().text_size(med(12.5)).text_color(c).child(s).into_any_element();
        let error = self.error.clone().map(|e| uno(e, t.mal));
        nota.map(|n| uno(n, t.apagado)).chain(error).collect()
    }

    fn pie(&self, cx: &mut Context<Self>) -> Div {
        let t = cx.global::<Tema>();
        let modo = self.modo();
        let tinta = if modo.peligro { t.mal } else { t.apagado };
        let permisos = div()
            .text_color(tinta)
            .child(icono(modo.icono, tinta))
            .child(div().min_w_0().truncate().child(tr!(modo.nombre)));
        let modelo = div()
            .child(div().max_w(med(260.)).min_w_0().truncate().child(self.nombre_modelo()))
            .child(icono("abajo", t.apagado));
        let aro = self.aro(cx).map(|(pct, d)| div().child(d).child(format!("{pct:.0}%")));
        let trabajando = self.trabajando();
        let vacio = self.editor.read(cx).texto().trim().is_empty() && self.adjuntos.is_empty();
        let puede = trabajando || !(vacio || self.barra.subiendo > 0 || self.conexion == Conexion::Cargando);
        // El mismo lugar y tamaño para mandar y para parar: nunca hacen falta los dos a la vez.
        let (ic, ayuda) = if trabajando {
            ("parar", tr!("Parar el turno (Esc)"))
        } else {
            ("enviar", tr!("Mandar (Enter)"))
        };
        let mandar = redondo("mandar", ic, ayuda, puede, t).when(puede, |d| {
            d.on_click(cx.listener(|c, e: &gpui::ClickEvent, _, cx| {
                if !c.trabajando() {
                    c.enviar(cx);
                } else if e.click_count() == 1 {
                    // El segundo clic de un doble clic en lo que había antes acá no tiene que frenar a claude.
                    c.parar(cx);
                }
            }))
        });
        // Con la caja vacía no hay nada que mandar: ese lugar ofrece hablar.
        let mandar = if vacio && !trabajando && self.barra.subiendo == 0 && self.conexion != Conexion::Cargando {
            redondo(
                "conversar",
                "conversar",
                tr!("Modo conversación: hablás, se manda solo y vuelve a escucharte"),
                false,
                t,
            )
            .cursor_pointer()
            .hover(|d| d.opacity(0.8))
            .on_click(cx.listener(|_, _, _, cx| cx.emit(Suceso::Dictar(Dictar::Conversar))))
        } else {
            mandar
        };
        let mas = piezas::accion("adjuntar", "mas", t.apagado, t)
            .tooltip(cartel(tr!("Adjuntar imágenes")))
            .on_click(cx.listener(|c, _, _, cx| c.elegir_imagenes(cx)));
        let dictar = piezas::accion("dictar", "microfono", t.apagado, t)
            .tooltip(cartel(tr!("Dictar el mensaje (Ctrl+Shift+M)")))
            .on_click(cx.listener(|_, _, _, cx| cx.emit(Suceso::Dictar(Dictar::Alternar))));
        let lectura = div().child(icono("letra", t.apagado).size(med(16.)));
        let permisos = self.boton_capa(Capa::Permisos, false, permisos, cx);
        let lectura = self.boton_capa(Capa::Lectura, false, lectura, cx);
        let aro = aro.map(|a| self.boton_capa(Capa::Contexto, true, a, cx));
        let modelo = self.boton_capa(Capa::Modelo, true, modelo, cx);
        div()
            .flex()
            .items_center()
            .gap_1()
            .child(mas)
            .child(permisos)
            .child(lectura)
            .child(div().flex_1())
            .children(aro)
            .child(modelo)
            .child(dictar)
            .child(div().w(med(4.)))
            .child(mandar)
    }

    /// Mientras se dicta: el tilde queda donde estaba el micrófono, y mandar donde siempre.
    fn pie_dictando(&self, v: &Voz, cx: &Context<Self>) -> Div {
        let t = cx.global::<Tema>();
        let pide = |d: Dictar| cx.listener(move |_, _: &gpui::ClickEvent, _, cx| cx.emit(Suceso::Dictar(d)));
        let fila = div().flex().items_center().gap_1().child(
            piezas::accion("voz-no", "cerrar", t.apagado, t)
                .tooltip(cartel(tr!("Descartar lo dictado (Esc)")))
                .on_click(pide(Dictar::Descartar)),
        );
        let medio = div().flex_1().min_w_0().truncate();
        let Voz::Grabando { niveles, segundos, mudo } = v else {
            return fila.child(
                medio
                    .h(med(30.))
                    .line_height(med(30.))
                    .text_color(t.apagado)
                    .child(tr!("Transcribiendo…")),
            );
        };
        let aviso = (*mudo && *segundos >= 3).then_some(tr!("No se oye nada"));
        fila.child(onda(niveles, *segundos, t))
            .child(medio.text_color(t.aviso).children(aviso))
            .child(
                piezas::accion("voz-si", "tilde", t.texto, t)
                    .tooltip(cartel(tr!("Terminar y dejarlo escrito (Ctrl+Shift+M)")))
                    .on_click(pide(Dictar::Alternar)),
            )
            .child(div().w(med(4.)))
            .child(redondo("voz-mandar", "enviar", tr!("Terminar y mandar (Enter)"), true, t).on_click(pide(Dictar::Mandar)))
    }

    /// Se sale con el mismo botón con el que se entró. Parar a claude va aparte: es otra cosa y no apaga el modo.
    fn pie_conversando(&self, x: &Turno, cx: &Context<Self>) -> Div {
        let t = cx.global::<Tema>();
        let texto: SharedString = match x {
            Turno::Oyendo(_) => tr!("Te escucho · Esc para salir").into(),
            Turno::Transcribiendo => tr!("Transcribiendo… · Esc para salir").into(),
            Turno::PorMandar(s) => trf!("Se manda en {s} s · Esc lo frena", "Sending in {s} s · Esc stops it").into(),
            Turno::Esperando if !self.pedidos.is_empty() => tr!("Claude espera tu permiso · Esc para salir").into(),
            Turno::Esperando => tr!("Claude está trabajando · Esc para salir").into(),
        };
        let onda = match x {
            Turno::Oyendo(n) => barras(n, t),
            _ => barras(&[], t),
        };
        let parar = (*x == Turno::Esperando && self.trabajando()).then(|| {
            piezas::accion("parar-turno", "parar", t.apagado, t)
                .tooltip(cartel(tr!("Parar a Claude")))
                .on_click(cx.listener(|c, _, _, cx| c.parar(cx)))
        });
        // El segundo clic de un doble clic al entrar cae acá: no tiene que apagarlo.
        let salir = redondo("no-conversar", "conversar", tr!("Salir del modo conversación (Esc)"), true, t).on_click(cx.listener(
            |_, e: &gpui::ClickEvent, _, cx| {
                if e.click_count() == 1 {
                    cx.emit(Suceso::Dictar(Dictar::Descartar));
                }
            },
        ));
        div()
            .flex()
            .items_center()
            .gap_2()
            .pl_1()
            .child(onda)
            .child(div().flex_1().min_w_0().truncate().pl_1().text_color(t.apagado).child(texto))
            .children(parar)
            .child(salir)
    }

    fn lista_barra(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let t = cx.global::<Tema>();
        let v = self.encontrados(cx);
        let nota = match (&self.barra.error, &self.barra.comandos) {
            (Some(e), _) => Some(e.clone()),
            (_, None) => Some(tr!("Cargando los comandos…").into()),
            _ if v.is_empty() => Some(tr!("Ningún comando coincide.").into()),
            _ => None,
        };
        let filas = v.into_iter().enumerate().map(|(i, c)| {
            let args = (!c.args.is_empty()).then(|| div().text_color(t.apagado).child(c.args.clone()));
            div()
                .id(("comando", i))
                .flex_none()
                .px_3()
                .py(med(6.))
                .rounded_md()
                .cursor_pointer()
                .when(i == self.barra.marcada, |d| d.bg(t.elegido))
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(div().flex_none().font_weight(FontWeight::SEMIBOLD).child(format!("/{}", c.name)))
                        .children(args.map(|a| a.min_w_0().truncate()))
                        .child(div().flex_1())
                        .child(div().flex_none().text_size(med(12.)).text_color(t.apagado).child(c.origin.clone())),
                )
                .child(
                    div()
                        .truncate()
                        .text_size(med(12.))
                        .text_color(t.apagado)
                        .child(c.description.replace('\n', " ")),
                )
                .on_hover(cx.listener(move |c, si: &bool, _, cx| {
                    if *si && c.barra.marcada != i {
                        c.barra.marcada = i;
                        cx.notify();
                    }
                }))
                .on_click(cx.listener(move |c, _, _, cx| c.poner_comando(i, cx)))
        });
        let filas: Vec<_> = filas.collect();
        div()
            .id("comandos")
            .occlude()
            .absolute()
            .bottom_full()
            .left_0()
            .right_0()
            .mb_2()
            .max_h(med(320.))
            .overflow_y_scroll()
            .track_scroll(&self.barra.rollo)
            .flex()
            .flex_col()
            .p_1()
            .rounded_lg()
            .bg(t.flota)
            .border_1()
            .border_color(t.linea_flota)
            .shadow_lg()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .children(nota.map(|n| div().px_3().py_2().text_color(t.apagado).child(n)))
            .children(filas)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_buscador_ordena_por_que_tan_bien_coincide() {
        let c = |n: &str, d: &str| Comando {
            name: n.into(),
            description: d.into(),
            ..Default::default()
        };
        let v = [c("preview", "x"), c("review", "y"), c("otro", "hace una review")];
        let nombres = |f: &str| buscar(&v, f).iter().map(|c| c.name.as_str()).collect::<Vec<_>>();
        assert_eq!(nombres("review"), ["review", "preview", "otro"]);
        assert_eq!(nombres("re"), ["review", "preview"]);
        assert_eq!((filtro("/Re"), filtro("/a b"), filtro("a/")), (Some("re".into()), None, None));
    }
}
