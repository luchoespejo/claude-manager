//! Otras PCs: la lista, cómo se abre la ventana de cada una y qué cambia cuando esta ventana es la de otra.
use std::io::{BufRead, BufReader};

use gpui::{Pixels, Point};

use super::*;
use crate::{
    medida::med,
    menu::Item,
    modal::{Formulario, Trabajo},
    piezas::accion,
    remoto::{self, Pc},
};

#[derive(Default, Deserialize)]
#[serde(default)]
struct Lista {
    #[serde(deserialize_with = "crate::api::nulo")]
    pcs: Vec<Pc>,
}

/// Cómo va la ventana de otra PC.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Remota {
    Conectando,
    Abierta,
}

enum Paso {
    Abierta,
    Falla(String),
    Cerrada,
}

/// La abre otro proceso de este mismo programa. Acá solo se sabe si llegó a abrir y cuándo se cerró; la clave de esa PC no pasa por acá.
fn lanzar(nombre: &str, tx: &mpsc::UnboundedSender<Paso>) -> anyhow::Result<()> {
    let exe = std::env::current_exe()?;
    // Recompilado con la ventana abierta, Linux le agrega « (deleted)» al nombre: el nuevo está en el mismo lugar.
    let exe = exe.to_string_lossy().trim_end_matches(" (deleted)").to_string();
    let mut hijo = Command::new(exe)
        .args(["--remoto", nombre])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut linea = String::new();
    if let Some(sale) = hijo.stdout.take() {
        BufReader::new(sale).read_line(&mut linea)?;
    }
    let paso = match linea.trim() {
        "lista" => Paso::Abierta,
        "" => Paso::Falla(tr!("la ventana no llegó a abrirse").into()),
        l => Paso::Falla(l.trim_start_matches("error: ").into()),
    };
    tx.unbounded_send(paso).ok();
    hijo.wait()?;
    Ok(())
}

impl Ventana {
    pub(super) fn leer_pcs(&self, cx: &mut Context<Self>) {
        // La lista de la otra PC no sirve acá: esas conexiones salen de ella, no de esta.
        if remoto::otra().is_some() {
            return;
        }
        let s = self.serv.clone();
        let t = cx.background_executor().spawn(async move { s.leer::<Lista>("/api/remotos") });
        cx.spawn(async move |this, cx| {
            if let Ok(l) = t.await {
                this.update(cx, |v, cx| {
                    v.pcs = l.pcs;
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    pub(super) fn abrir_pc(&mut self, nombre: String, cx: &mut Context<Self>) {
        match self.remotas.get(&nombre) {
            Some(Remota::Abierta) => {
                return self.decir(
                    trf!("{nombre} ya tiene una ventana abierta", "{nombre} already has an open window"),
                    cx,
                );
            }
            Some(Remota::Conectando) => return,
            None => {}
        }
        self.remotas.insert(nombre.clone(), Remota::Conectando);
        cx.notify();
        let (tx, mut pasos) = mpsc::unbounded();
        let n = nombre.clone();
        std::thread::spawn(move || {
            if let Err(e) = lanzar(&n, &tx) {
                tx.unbounded_send(Paso::Falla(format!("{e:#}"))).ok();
            }
            tx.unbounded_send(Paso::Cerrada).ok();
        });
        cx.spawn(async move |this, cx| {
            while let Some(p) = pasos.next().await {
                let vivo = this.update(cx, |v, cx| {
                    match p {
                        Paso::Abierta => {
                            v.remotas.insert(nombre.clone(), Remota::Abierta);
                        }
                        Paso::Falla(e) => v.avisar(trf!("No se pudo abrir {nombre}: {e}", "Couldn't open {nombre}: {e}"), cx),
                        Paso::Cerrada => {
                            v.remotas.remove(&nombre);
                        }
                    }
                    cx.notify();
                });
                if vivo.is_err() {
                    return;
                }
            }
        })
        .detach();
    }

    fn agregar_pc(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let antes = self.pcs.clone();
        let armar = move |f: &Formulario, cx: &App| -> Result<Trabajo, SharedString> {
            let [name, ssh, runtime, puerto] = ["nombre", "destino", "carpeta", "puerto"].map(|c| f.valor(c, cx));
            if name.is_empty() || ssh.is_empty() || runtime.is_empty() {
                return Err(tr!("Faltan datos: solo el puerto es opcional.").into());
            }
            let port = match puerto.as_str() {
                "" => 0,
                p => p
                    .parse()
                    .map_err(|_| tr!("El puerto tiene que ser un número entre 1024 y 65535."))?,
            };
            let mut todas = antes.clone();
            todas.push(Pc { name, ssh, port, runtime });
            Ok(Box::new(move |s| s.pedir("PUT", "/api/remotos", json!(todas))))
        };
        let listo = |v: &mut Self, r: Value, _: &mut Window, cx: &mut Context<Self>| {
            v.pcs = serde_json::from_value::<Lista>(r).unwrap_or_default().pcs;
            v.contar(tr!("PC agregada", "PC added"), cx);
        };
        let f = cx.new(|cx| {
            Formulario::new(tr!("Agregar otra PC"), tr!("Agregar"), armar, std::rc::Rc::new(listo), cx)
                .texto(tr!("Se entra por SSH: la clave de esta máquina tiene que estar autorizada en la otra, y allá tiene que estar andando Claude Manager."))
                .campo("nombre", tr!("Nombre"), tr!("Escritorio"), "", cx)
                .campo("destino", tr!("Destino SSH"), tr!("usuario@host, o un alias de ~/.ssh/config"), "", cx)
                .campo("carpeta", tr!("Carpeta de estado"), tr!("~/…/.runtime-8790, la que tiene el archivo token"), "", cx)
                .campo("puerto", tr!("Puerto"), "8790", "", cx)
        });
        self.abrir_formulario(f, window, cx);
    }

    fn quitar_pc(&mut self, nombre: String, window: &mut Window, cx: &mut Context<Self>) {
        let texto = tr!("Se borra de esta lista. En la otra PC no cambia nada.");
        let d = cx.new(|cx| {
            Dialogo::confirmar(
                trf!("¿Sacar «{nombre}» de la lista?", "Remove “{nombre}” from the list?"),
                texto,
                tr!("Quitar"),
                cx,
            )
        });
        let quitar = move |v: &mut Self, _: String, _: bool, _: &mut Window, cx: &mut Context<Self>| {
            let quedan: Vec<Pc> = v.pcs.iter().filter(|p| p.name != nombre).cloned().collect();
            v.pcs = quedan.clone();
            let este = cx.weak_entity();
            let volver = move |cx: &mut Context<Self>| {
                // Si no se pudo guardar, que se vea lo que de verdad hay.
                cx.defer(move |cx| drop(este.update(cx, |v, cx| v.leer_pcs(cx))));
            };
            v.pedir_o("PUT", "/api/remotos".into(), json!(quedan), volver, cx);
            cx.notify();
        };
        self.preguntar(d, Box::new(quitar), window, cx);
    }

    pub(super) fn menu_pcs(&mut self, donde: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let mut items: Vec<Item> = vec![];
        for p in &self.pcs {
            let n = p.name.clone();
            let estado = self.remotas.get(&p.name);
            let i = Item::new(p.name.clone(), move |v, _, cx| v.abrir_pc(n.clone(), cx)).icono("pc");
            items.push(i.apagado(estado.is_some()).tecla(match estado {
                Some(Remota::Abierta) => "abierta",
                Some(Remota::Conectando) => tr!("conectando…"),
                None => "",
            }));
        }
        let mas = Item::new(tr!("Agregar una PC…"), |v, window, cx| v.agregar_pc(window, cx)).icono("mas");
        items.push(if items.is_empty() { mas } else { mas.raya() });
        let quitar: Vec<Item> = self
            .pcs
            .iter()
            .map(|p| {
                let n = p.name.clone();
                Item::new(p.name.clone(), move |v, window, cx| v.quitar_pc(n.clone(), window, cx))
            })
            .collect();
        items.push(
            Item::sub(tr!("Quitar de la lista"), quitar.clone())
                .icono("borrar")
                .apagado(quitar.is_empty()),
        );
        self.abrir_menu(tr!("Trabajar en otra PC").into(), items, donde, window, cx);
    }

    /// Con una sola PC guardada, el renglón es esa PC y un clic la abre: es el caso de todos los días.
    pub(super) fn fila_pcs(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if remoto::otra().is_some() {
            return None;
        }
        let t = cx.global::<Tema>();
        let una = match self.pcs.as_slice() {
            [p] => Some(p.name.clone()),
            _ => None,
        };
        let estado = match &una {
            Some(n) => self.remotas.get(n).copied(),
            None => self.remotas.values().next().copied(),
        };
        let (texto, c) = match estado {
            Some(Remota::Abierta) => (tr!("abierta", "open"), t.bien),
            Some(Remota::Conectando) => (tr!("conectando…"), t.apagado),
            None => ("", t.apagado),
        };
        let ayuda = match &una {
            Some(n) => trf!("Abrir el Claude Manager de {n}, por SSH", "Open {n}'s Claude Manager over SSH"),
            None => tr!("Abrir el Claude Manager de otra PC, por SSH").into(),
        };
        let mas = una.is_some().then(|| {
            accion("pcs-mas", "puntos", t.apagado, t)
                .size(med(22.))
                .opacity(0.)
                .group_hover("g-pcs", |d| d.opacity(1.))
                .tooltip(cartel(tr!("Agregar o quitar una PC")))
                .on_click(cx.listener(|v, e: &gpui::ClickEvent, window, cx| {
                    cx.stop_propagation();
                    v.menu_pcs(e.position(), window, cx);
                }))
        });
        Some(
            fila("pcs".into(), med(30.), med(8.), false, t)
                .group("g-pcs")
                .child(icono("pc", t.apagado).size(med(15.)))
                .child(nombre(una.as_deref().unwrap_or(tr!("Otras PCs"))))
                .children(mas)
                .when(!texto.is_empty(), |d| {
                    d.child(div().flex_none().text_size(med(11.)).text_color(acercar(c, t)).child(texto))
                })
                .tooltip(cartel(ayuda))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(|v, e: &gpui::MouseDownEvent, window, cx| v.menu_pcs(e.position, window, cx)),
                )
                .on_click(cx.listener(move |v, e: &gpui::ClickEvent, window, cx| match una.clone() {
                    Some(n) => v.abrir_pc(n, cx),
                    None => v.menu_pcs(e.position(), window, cx),
                }))
                .into_any_element(),
        )
    }

    // ---------------------------------------------------------------- cuando esta es la ventana de otra PC

    pub fn seguir_tunel(&mut self, mut c: remoto::Conexion, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            while let Some(hay) = c.cambios.next().await {
                let vivo = this.update(cx, |v, cx| {
                    v.cortada = !hay;
                    cx.notify();
                });
                if vivo.is_err() {
                    return;
                }
            }
        })
        .detach();
    }

    /// De qué PC es esta ventana. Va arriba y no se puede ocultar: escribir en la máquina equivocada sale caro.
    pub(super) fn de_que_pc(&self, t: &Tema) -> Option<AnyElement> {
        let o = remoto::otra()?;
        let (c, texto) = if self.cortada {
            (
                t.mal,
                trf!("{} · sin conexión, reintentando…", "{} · no connection, retrying…", o.nombre),
            )
        } else {
            (t.acento, o.nombre.clone())
        };
        Some(
            div()
                .id("de-que-pc")
                .flex()
                .flex_none()
                .items_center()
                .gap_2()
                .h(med(26.))
                .px_2()
                .rounded_md()
                .border_1() // con borde y sin fondo: las pestañas elegidas son las que van pintadas
                .border_color(c.opacity(0.5))
                .text_size(med(12.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(acercar(c, t))
                .child(icono("pc", c))
                .child(texto)
                .tooltip(cartel(trf!(
                    "Esta ventana trabaja en {}, por SSH ({})",
                    "This window works on {}, over SSH ({})",
                    o.nombre,
                    o.ssh
                )))
                .into_any_element(),
        )
    }
}

/// Corre un programa de esta máquina y lo espera en otro hilo, para que no quede un proceso zombi.
pub(super) fn correr_aca(programa: &str, args: &[String], carpeta: Option<&str>) -> std::io::Result<()> {
    let mut c = crate::sistema::orden(programa);
    c.args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    if let Some(d) = carpeta {
        c.current_dir(d);
    }
    let mut hijo = c.spawn()?;
    std::thread::spawn(move || hijo.wait());
    Ok(())
}
