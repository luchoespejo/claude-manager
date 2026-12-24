//! Lo que se le puede hacer a una sesión, a un workspace o a un repo. El clic derecho y los iconos llaman a lo mismo.
use gpui::{Pixels, Point};

use super::*;
use crate::{
    api::{Pendiente, Resuelta, Workspace},
    dialogo::{Extra, Respuesta},
    enlaces::Cosa,
    menu::{Eleccion, Item},
    terminal::Toque,
};

pub(super) const COLORES: [(&str, &str); 8] = [
    ("#7aa2f7", "Azul"),
    ("#4fd18b", "Verde"),
    ("#ffb454", "Ámbar"),
    ("#ff5d6c", "Rojo"),
    ("#c792ea", "Violeta"),
    ("#5fd7d7", "Celeste"),
    ("#ff8a3d", "Naranja"),
    ("#a6adbb", "Gris"),
];

fn cuantos(n: usize, uno: &str, varios: &str) -> String {
    format!("{n} {}", if n == 1 { uno } else { varios })
}

impl Ventana {
    // ---------------------------------------------------------------- lo que se abre encima

    /// El foco de lo que esté abierto encima de la ventana, si hay algo.
    pub(super) fn foco_de_arriba(&self, cx: &App) -> Option<FocusHandle> {
        let menu = self.menu.as_ref().map(|m| m.read(cx).foco.clone());
        let dialogo = || self.dialogo.as_ref().map(|(d, _)| d.read(cx).foco(cx));
        let modal = || self.modal.as_ref().map(|(_, f)| f.clone());
        let nueva = || self.nueva.as_ref().map(|n| n.read(cx).buscador.read(cx).foco.clone());
        menu.or_else(dialogo)
            .or_else(modal)
            .or_else(nueva)
            .or_else(|| self.panel.map(|_| self.foco.clone()))
            .or_else(|| self.frente.as_ref().map(|(x, _)| x.read(cx).foco.clone()))
    }

    /// Antes de abrir algo encima: anota quién tenía el foco.
    pub(super) fn tapar(&mut self, window: &Window, cx: &mut Context<Self>) {
        cx.global_mut::<Tapada>().si = true;
        if self.volver.is_none() {
            self.volver = window.focused(cx);
        }
        self.panel = None;
        self.menu = None;
    }

    /// Cierra lo que esté abierto encima y devuelve el foco.
    pub(super) fn destapar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.global_mut::<Tapada>().si = false;
        (self.menu, self.dialogo, self.panel, self.nueva, self.modal) = (None, None, None, None, None);
        let actual = self.foco_principal(cx);
        let foco = self.volver.take().or(actual).unwrap_or(self.foco.clone());
        window.focus(&foco, cx);
        cx.notify();
    }

    pub fn abrir_menu(&mut self, titulo: String, items: Vec<Item>, donde: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        self.tapar(window, cx);
        let m = cx.new(|cx| Menu::new(titulo, items, donde, cx));
        cx.subscribe_in(&m, window, |v, _, e, window, cx| {
            v.destapar(window, cx);
            if let Eleccion::Hacer(a) = e {
                a(v, window, cx);
            }
        })
        .detach();
        window.focus(&m.read(cx).foco.clone(), cx);
        self.menu = Some(m);
        cx.notify();
    }

    pub fn preguntar(&mut self, d: Entity<Dialogo>, al_aceptar: AlAceptar, window: &mut Window, cx: &mut Context<Self>) {
        self.tapar(window, cx);
        cx.subscribe_in(&d, window, |v, _, r, window, cx| {
            let hacer = v.dialogo.take().map(|(_, f)| f);
            v.destapar(window, cx);
            if let (Respuesta::Aceptar(texto, si), Some(f)) = (r, hacer) {
                f(v, texto.clone(), *si, window, cx);
            }
        })
        .detach();
        window.focus(&d.read(cx).foco(cx), cx);
        self.dialogo = Some((d, al_aceptar));
        cx.notify();
    }

    pub fn abrir_modal(&mut self, vista: AnyView, foco: FocusHandle, window: &mut Window, cx: &mut Context<Self>) {
        self.tapar(window, cx);
        window.focus(&foco, cx);
        self.modal = Some((vista, foco));
        cx.notify();
    }

    pub fn abrir_formulario(&mut self, f: Entity<Formulario>, window: &mut Window, cx: &mut Context<Self>) {
        Self::atender(&f, window, cx);
        let foco = f.read(cx).foco(cx);
        self.abrir_modal(f.into(), foco, window, cx);
    }

    pub fn cerrar_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.modal.is_some() {
            self.destapar(window, cx);
        }
    }

    /// Hace lo que pidió un formulario. Se cierra recién cuando el servidor lo aceptó; si se cerró antes, el resultado se avisa igual.
    pub fn trabajar(&mut self, t: Trabajo, listo: Listo, al_fallar: AlFallar, window: &mut Window, cx: &mut Context<Self>) {
        let (s, de) = (self.serv.clone(), self.modal.as_ref().map(|(m, _)| m.entity_id()));
        let t = cx.background_executor().spawn(async move { t(&s) });
        cx.spawn_in(window, async move |this, cx| {
            let r = t.await;
            this.update_in(cx, |v, window, cx| match r {
                Ok(r) => {
                    if v.modal.as_ref().map(|(m, _)| m.entity_id()) == de {
                        v.cerrar_modal(window, cx);
                    }
                    listo(v, r, window, cx);
                }
                Err(e) => {
                    let motivo = format!("{e:#}");
                    if !al_fallar(motivo.clone().into(), cx) {
                        v.avisar(motivo, cx);
                    }
                }
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn pedir_nombre(
        &mut self,
        titulo: &'static str,
        valor: &str,
        al_aceptar: impl FnOnce(&mut Self, String, &mut Window, &mut Context<Self>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let d = cx.new(|cx| Dialogo::pedir(titulo, valor, tr!("Guardar"), cx));
        self.preguntar(d, Box::new(|v, n, _, window, cx| al_aceptar(v, n, window, cx)), window, cx);
    }

    // ---------------------------------------------------------------- menús

    pub fn menu_sesion(&mut self, id: &str, donde: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(s) = self.una(id) else { return };
        let t = cx.global::<Tema>();
        let i = || s.id.clone();
        let [i1, i2, i3, i4, i5, i6]: [String; 6] = std::array::from_fn(|_| i());
        let (c1, c2, c3) = (s.cwd.clone(), s.cwd.clone(), s.cwd.clone());
        let claude = s.kind == "claude";
        let otro_modo = match s.en_chat() {
            true => (tr!("Ver como terminal"), "terminal", "terminal"),
            false => (tr!("Ver como chat"), "chat", "charla"),
        };
        let mut cuentas: Vec<&Cuenta> = self.cuentas.values().filter(|c| c.name != s.profile).collect();
        cuentas.sort_by(|a, b| a.name.cmp(&b.name));
        let cuentas: Vec<Item> = cuentas
            .into_iter()
            .map(|c| {
                let cuerpo = json!({"workspace": s.workspace, "profile": c.name, "cwd": s.cwd, "kind": "claude"});
                let hacer = move |v: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                    v.traer_sesion("/api/sessions".into(), cuerpo.clone(), window, cx)
                };
                Item::new(c.nombre().to_string(), hacer).color(color(&c.color, t.apagado))
            })
            .collect();
        let mut destinos: Vec<Item> = vec![];
        for w in self.estado.workspaces.iter().filter(|w| w.id != s.workspace) {
            let (id, ws) = (i(), w.id.clone());
            let hacer = move |v: &mut Self, _: &mut Window, cx: &mut Context<Self>| v.mover(id.clone(), ws.clone(), cx);
            destinos.push(Item::new(w.name.clone(), hacer).color(color(&w.color, t.acento)));
        }
        let suya = i();
        let nuevo = Item::new(tr!("Workspace nuevo…"), move |v, window, cx| {
            v.nuevo_workspace(Some(suya.clone()), window, cx)
        });
        destinos.push(if destinos.is_empty() { nuevo } else { nuevo.raya() });
        let suya = i();
        let grilla = if self.en_grilla() && self.acomodo.celdas.contains(&s.id) {
            Item::new(tr!("Quitar de la grilla"), move |v, window, cx| {
                v.quitar_de_la_grilla(&suya, window, cx)
            })
        } else {
            Item::new(tr!("Ver al lado"), move |v, window, cx| v.al_lado(&suya, window, cx)).apagado(self.elegida.as_ref() == Some(&s.id))
        };
        let grilla = grilla.icono("grilla");
        let items = vec![
            Item::new(tr!("Renombrar"), move |v, window, cx| v.renombrar(&i1, window, cx))
                .icono("lapiz")
                .tecla(tr!("doble clic")),
            Item::new(tr!("Marcar como vista"), move |v, _, cx| {
                v.pedir("POST", format!("/api/sessions/{i2}/seen"), json!({}), cx)
            })
            .icono("ojo")
            .apagado(s.state != "done"),
            grilla,
            Item::sub(tr!("Mover a workspace"), destinos).icono("mover"),
            self.item_tarjeta(&s, cx),
            Item::new(tr!("Abrir en VS Code"), move |v, _, cx| v.abrir_en("vscode", &c1, cx))
                .icono("vscode")
                .raya(),
            Item::new(tr!("Abrir la carpeta"), move |v, _, cx| v.abrir_en("folder", &c2, cx))
                .icono("carpeta")
                .apagado(remoto::otra().is_some()),
            Item::new(tr!("Copiar la ruta"), move |_, _, cx| crate::portapapeles::copiar(c3.clone(), cx)).icono("copiar"),
            // También acá: con poco ancho la cabecera esconde el selector.
            Item::new(otro_modo.0, move |v, window, cx| v.cambiar_modo(&i6, otro_modo.1, window, cx))
                .icono(otro_modo.2)
                .apagado(!claude || s.state == "working")
                .raya(),
            Item::new(tr!("Bifurcar la conversación"), move |v, window, cx| v.bifurcar(&i3, window, cx))
                .icono("bifurcar")
                .apagado(!claude || s.claude_session.is_empty()),
            Item::new(tr!("Reiniciar"), move |v, window, cx| v.reiniciar(&i4, window, cx)).icono("reiniciar"),
            Item::sub(tr!("Abrir con otra cuenta"), cuentas.clone())
                .icono("persona")
                .apagado(cuentas.is_empty()),
            Item::new(tr!("Cerrar la sesión"), move |v, window, cx| v.cerrar_sesion(&i5, window, cx))
                .icono("cerrar")
                .tecla(tr!("clic del medio"))
                .peligro()
                .raya(),
        ];
        self.abrir_menu(s.titulo(), items, donde, window, cx);
    }

    pub(super) fn menu_workspace(&mut self, w: &Workspace, donde: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let t = cx.global::<Tema>();
        let ids: Vec<String> = self.estado.workspaces.iter().map(|x| x.id.clone()).collect();
        let Some(i) = ids.iter().position(|x| *x == w.id) else { return };
        let ultimo = ids.len() - 1;
        // El orden guardado puede venir repetido: se renumera la lista entera.
        let correr = move |a: usize, b: usize| {
            let mut ids = ids.clone();
            ids.swap(a.min(ultimo), b.min(ultimo));
            move |v: &mut Self, _: &mut Window, cx: &mut Context<Self>| {
                for (n, id) in ids.iter().enumerate() {
                    v.pedir("PATCH", format!("/api/workspaces/{id}"), json!({"order": n + 1}), cx);
                }
            }
        };
        let colores = COLORES.map(|(c, nombre)| {
            let ruta = format!("/api/workspaces/{}", w.id);
            let hacer = move |v: &mut Self, _: &mut Window, cx: &mut Context<Self>| v.pedir("PATCH", ruta.clone(), json!({"color": c}), cx);
            Item::new(tr!(nombre), hacer).color(color(c, t.acento))
        });
        let (w1, w2, w3) = (w.id.clone(), w.clone(), w.clone());
        let items = vec![
            Item::new(tr!("Nueva sesión acá"), move |v, window, cx| {
                v.abrir_nueva(Some(w1.clone()), window, cx)
            })
            .icono("mas"),
            Item::new(tr!("Renombrar"), move |v, window, cx| {
                let ruta = format!("/api/workspaces/{}", w2.id);
                let guardar =
                    move |v: &mut Self, n: String, _: &mut Window, cx: &mut Context<Self>| v.pedir("PATCH", ruta, json!({"name": n}), cx);
                v.pedir_nombre(tr!("Renombrar el workspace"), &w2.name, guardar, window, cx);
            })
            .icono("lapiz"),
            Item::sub("Color", colores.into()).icono("opciones"),
            Item::new(tr!("Subir"), correr(i, i.saturating_sub(1))).apagado(i == 0).raya(),
            Item::new(tr!("Bajar"), correr(i, i + 1)).apagado(i == ultimo),
            Item::new(tr!("Workspace nuevo…"), |v, window, cx| v.nuevo_workspace(None, window, cx)).icono("carpeta-nueva"),
            Item::new(tr!("Borrar el workspace"), move |v, window, cx| v.borrar_workspace(&w3, window, cx))
                .icono("borrar")
                .peligro()
                .apagado(ultimo == 0)
                .raya(),
        ];
        self.abrir_menu(w.name.clone(), items, donde, window, cx);
    }

    pub(super) fn menu_repo(
        &mut self,
        ws: &str,
        repo: &str,
        raiz: &str,
        donde: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (ws, r1, r2, r3) = (ws.to_string(), raiz.to_string(), raiz.to_string(), raiz.to_string());
        let items = vec![
            Item::new(tr!("Nueva sesión en este repo"), move |v, window, cx| {
                v.abrir_nueva(Some(ws.clone()), window, cx);
                v.en_nueva(cx, |n, cx| n.en(&r1, cx));
            })
            .icono("mas"),
            Item::new(tr!("Abrir en VS Code"), move |v, _, cx| v.abrir_en("vscode", &r2, cx)).icono("vscode"),
            Item::new(tr!("Abrir la carpeta"), move |v, _, cx| v.abrir_en("folder", &r3, cx))
                .icono("carpeta")
                .apagado(remoto::otra().is_some()),
        ];
        self.abrir_menu(repo.into(), items, donde, window, cx);
    }

    pub(super) fn menu_lista(&mut self, donde: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let formas = [
            ("inicial", tr!("Cuenta: inicial con color")),
            ("punto", tr!("Cuenta: solo el color")),
            ("nombre", tr!("Cuenta: nombre")),
        ];
        let mut items: Vec<Item> = formas
            .into_iter()
            .map(|(clave, texto)| {
                let elegir = move |v: &mut Self, _: &mut Window, cx: &mut Context<Self>| {
                    v.acomodo.cuenta = clave.into();
                    v.acomodo.guardar();
                    cx.notify();
                };
                Item::new(texto, elegir).marcado(self.acomodo.cuenta == clave)
            })
            .collect();
        items.push(Item::new(tr!("Temas y colores…"), |v, window, cx| v.abrir_apariencia(window, cx)).raya());
        items.push(Item::new(tr!("Ajustes…"), |v, window, cx| v.ver_ajustes(window, cx)).tecla("Ctrl+,"));
        items.push(Item::new(tr!("Workspace nuevo…"), |v, window, cx| v.nuevo_workspace(None, window, cx)).raya());
        self.abrir_menu(tr!("Cómo se ve la lista").into(), items, donde, window, cx);
    }

    // ---------------------------------------------------------------- acciones

    pub(super) fn una(&self, id: &str) -> Option<Sesion> {
        self.estado.sessions.iter().find(|s| s.id == id).cloned()
    }

    pub(super) fn en_nueva(&mut self, cx: &mut Context<Self>, hacer: impl FnOnce(&mut Nueva, &mut Context<Nueva>)) {
        if let Some(n) = &self.nueva {
            n.update(cx, hacer);
        }
    }

    pub(super) fn retomar_en(&mut self, carpeta: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.abrir_nueva(None, window, cx);
        self.en_nueva(cx, |n, cx| n.retomar(carpeta, cx));
    }

    /// Lo que se toca en una terminal de esa sesión, sea la suya o la de abajo.
    pub(super) fn atender_toques(&self, t: &Entity<Terminal>, id: &str, window: &Window, cx: &mut Context<Self>) {
        let id = id.to_string();
        cx.subscribe_in(t, window, move |v, t, e: &Toque, window, cx| match e {
            Toque::Aviso(a) => v.avisar(a.clone(), cx),
            Toque::Abrir { cosa: Cosa::Web(u), .. } => v.abrir_en("browser", u, cx),
            Toque::Abrir { cosa, pistas, donde } => v.menu_cosa(&id, cosa.clone(), pistas.clone(), vec![], *donde, window, cx),
            Toque::Menu { cosa, pistas, donde } => {
                let suyo = v.menu_terminal(&id, t, *donde, cx);
                match cosa {
                    Some(c) => v.menu_cosa(&id, c.clone(), pistas.clone(), suyo, *donde, window, cx),
                    None => v.abrir_menu("Terminal".into(), suyo, *donde, window, cx),
                }
            }
        })
        .detach();
    }

    pub(super) fn atender_chat(&self, c: &Entity<Chat>, id: &str, window: &Window, cx: &mut Context<Self>) {
        let id = id.to_string();
        cx.subscribe_in(c, window, move |v, c, e: &chat::Suceso, window, cx| match e {
            chat::Suceso::Lectura(l) => {
                cx.set_global(*l);
                (v.acomodo.letra_chat, v.acomodo.ancho_chat) = (l.letra, l.ancho);
                v.acomodo.guardar();
            }
            chat::Suceso::Borrador => v.guardar_borradores(cx),
            chat::Suceso::Dictar(d) => v.dictar_en_chat(*d, window, cx),
            chat::Suceso::Toque(Toque::Aviso(a)) => v.avisar(a.clone(), cx),
            chat::Suceso::Toque(Toque::Abrir { cosa: Cosa::Web(u), .. }) => v.abrir_en("browser", u, cx),
            chat::Suceso::Toque(Toque::Abrir { cosa, pistas, donde }) => {
                v.menu_cosa(&id, cosa.clone(), pistas.clone(), vec![], *donde, window, cx)
            }
            chat::Suceso::Toque(Toque::Menu { cosa, pistas, donde }) => {
                let suyo = v.menu_chat(&id, c, *donde, cx);
                match cosa {
                    Some(x) => v.menu_cosa(&id, x.clone(), pistas.clone(), suyo, *donde, window, cx),
                    None => v.abrir_menu(tr!("Conversación").into(), suyo, *donde, window, cx),
                }
            }
        })
        .detach();
    }

    fn menu_chat(&self, id: &str, c: &Entity<Chat>, donde: Point<Pixels>, cx: &App) -> Vec<Item> {
        let (c1, c2, id) = (c.clone(), c.clone(), id.to_string());
        let mut v = vec![
            Item::new(tr!("Copiar"), move |_, _, cx| c1.update(cx, |c, cx| c.copiar(cx)))
                .icono("copiar")
                .tecla("Ctrl+C")
                .apagado(!c.read(cx).hay_seleccion()),
        ];
        v.extend(
            c.read(cx)
                .copiables()
                .iter()
                .cloned()
                .map(|(nombre, texto)| Item::new(nombre, move |v, _, cx| v.copiar(&texto, cx)).icono("copiar")),
        );
        v.push(
            Item::new(tr!("Seleccionar todo"), move |_, _, cx| {
                c2.update(cx, |c, cx| c.seleccionar_todo(cx))
            })
            .icono("seleccion"),
        );
        v.push(
            Item::new(tr!("Opciones de la sesión…"), move |v, window, cx| {
                v.menu_sesion(&id, donde, window, cx)
            })
            .icono("opciones")
            .raya(),
        );
        v
    }

    fn menu_terminal(&self, id: &str, t: &Entity<Terminal>, donde: Point<Pixels>, cx: &App) -> Vec<Item> {
        let (t1, t2, t3, t4, id) = (t.clone(), t.clone(), t.clone(), t.clone(), id.to_string());
        vec![
            Item::new(tr!("Copiar"), move |_, _, cx| t1.update(cx, |t, cx| t.copiar(cx)))
                .icono("copiar")
                .tecla("Ctrl+Shift+C")
                .apagado(!t.read(cx).hay_seleccion()),
            Item::new(tr!("Pegar"), move |_, _, cx| t2.update(cx, |t, cx| t.pegar(cx)))
                .icono("pegar")
                .tecla("Ctrl+Shift+V"),
            Item::new(tr!("Seleccionar todo"), move |_, _, cx| {
                t3.update(cx, |t, cx| t.seleccionar_todo(cx))
            })
            .icono("seleccion"),
            Item::new(tr!("Borrar lo que quedó arriba"), move |_, _, cx| {
                t4.update(cx, |t, cx| t.olvidar(cx))
            })
            .icono("borrar"),
            Item::new(tr!("Opciones de la sesión…"), move |v, window, cx| {
                v.menu_sesion(&id, donde, window, cx)
            })
            .icono("opciones")
            .raya(),
        ]
    }

    /// Qué se puede hacer con una URL o con un archivo que nombró claude. `resto` va abajo: lo propio de donde se hizo clic.
    #[expect(clippy::too_many_arguments, reason = "cinco datos del clic, más la ventana y el contexto")]
    pub(super) fn menu_cosa(
        &mut self,
        id: &str,
        cosa: Cosa,
        pistas: Vec<String>,
        mut resto: Vec<Item>,
        donde: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(i) = resto.first_mut() {
            *i = i.clone().raya();
        }
        let (ruta, linea) = match cosa {
            Cosa::Web(u) => {
                let (abre, copia) = (u.clone(), u.clone());
                let mut items = vec![
                    Item::new(tr!("Abrir en el navegador"), move |v, _, cx| v.abrir_en("browser", &abre, cx)).icono("afuera"),
                    Item::new(tr!("Copiar la URL"), move |v, _, cx| v.copiar(&copia, cx)).icono("copiar"),
                ];
                items.extend(resto);
                return self.abrir_menu(u, items, donde, window, cx);
            }
            Cosa::Ruta { ruta, linea } => (ruta, linea),
        };
        // En el texto de un pull request ajeno no hay carpeta donde buscarlo.
        if id.is_empty() {
            let copia = ruta.clone();
            let mut items = vec![Item::new(tr!("Copiar la ruta"), move |v, _, cx| v.copiar(&copia, cx)).icono("copiar")];
            items.extend(resto);
            return self.abrir_menu(ruta, items, donde, window, cx);
        }
        // Solo el servidor sabe dónde está parada la sesión y si el archivo existe.
        let (s, id, pedida) = (self.serv.clone(), id.to_string(), ruta.clone());
        let sesion = id.clone();
        // Desde la carpeta de la sesión: entera, dos archivos que se llaman igual se cortan y se ven idénticos.
        let base = self
            .una(&id)
            .map(|s| format!("{}/", s.cwd.trim_end_matches('/')))
            .unwrap_or_default();
        let vista = move |r: &str| match r.strip_prefix(&base) {
            Some(x) if !x.is_empty() => x.to_string(),
            _ => corta(r),
        };
        let t = cx.background_executor().spawn(async move {
            let mut q = vec![("session", id.as_str()), ("path", pedida.as_str())];
            q.extend(pistas.iter().map(|p| ("hint", p.as_str())));
            s.leer_con::<Resuelta>("/api/resolve", &q)
        });
        cx.spawn_in(window, async move |this, cx| {
            let r = t.await;
            this.update_in(cx, |v, window, cx| {
                let r = match r {
                    Ok(r) => r,
                    Err(e) => return v.avisar(trf!("No se pudo buscar el archivo: {e:#}", "Couldn't look for the file: {e:#}"), cx),
                };
                let renglon = if linea > 0 {
                    trf!(" (línea {linea})", " (line {linea})")
                } else {
                    String::new()
                };
                let (titulo, mut items) = if r.candidates.is_empty() {
                    (vista(&r.path), v.items_archivo(&sesion, &r, linea))
                } else {
                    let cada = r
                        .candidates
                        .iter()
                        .map(|c| Item::sub(vista(&c.path), v.items_archivo(&sesion, c, linea)));
                    (
                        trf!("{} archivos se llaman {ruta}", "{} files are named {ruta}", r.candidates.len()),
                        cada.collect(),
                    )
                };
                items.extend(resto);
                v.abrir_menu(titulo + &renglon, items, donde, window, cx);
            })
            .ok();
        })
        .detach();
    }

    pub fn copiar(&mut self, texto: &str, cx: &mut Context<Self>) {
        crate::portapapeles::copiar(texto, cx);
        self.contar(tr!("Copiado"), cx);
    }

    pub(super) fn mover(&mut self, id: String, ws: String, cx: &mut Context<Self>) {
        self.pedir("PATCH", format!("/api/sessions/{id}"), json!({"workspace": ws}), cx);
    }

    pub(super) fn renombrar(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(s) = self.una(id) else { return };
        let ruta = format!("/api/sessions/{id}");
        let guardar = move |v: &mut Self, n: String, _: &mut Window, cx: &mut Context<Self>| v.pedir("PATCH", ruta, json!({"name": n}), cx);
        self.pedir_nombre(tr!("Renombrar la sesión"), &s.name, guardar, window, cx);
    }

    /// Con `sesion`, además la muda al que se crea.
    fn nuevo_workspace(&mut self, sesion: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let (s, n) = (self.serv.clone(), self.estado.workspaces.len());
        let crear = move |_: &mut Self, nombre: String, _: &mut Window, cx: &mut Context<Self>| {
            let t = cx.background_executor().spawn(async move {
                let w: Workspace = s.pedir(
                    "POST",
                    "/api/workspaces",
                    json!({"name": nombre, "color": COLORES[n % COLORES.len()].0}),
                )?;
                if let Some(id) = sesion {
                    s.enviar("PATCH", &format!("/api/sessions/{id}"), json!({"workspace": w.id}))?;
                }
                anyhow::Ok(())
            });
            cx.spawn(async move |this, cx| {
                if let Err(e) = t.await {
                    this.update(cx, |v, cx| {
                        v.avisar(
                            trf!("No se pudo crear el workspace: {e:#}", "Couldn't create the workspace: {e:#}"),
                            cx,
                        )
                    })
                    .ok();
                }
            })
            .detach();
        };
        self.pedir_nombre(tr!("Workspace nuevo"), "", crear, window, cx);
    }

    fn borrar_workspace(&mut self, w: &Workspace, window: &mut Window, cx: &mut Context<Self>) {
        let n = self.estado.sessions.iter().filter(|s| s.workspace == w.id).count();
        // El servidor muda las sesiones al primero de los que quedan.
        let otro = self
            .estado
            .workspaces
            .iter()
            .find(|x| x.id != w.id)
            .map(|x| x.name.clone())
            .unwrap_or_default();
        let texto = match n {
            0 => tr!("No tiene sesiones.").into(),
            1 => trf!("Su sesión pasa a «{otro}».", "Its session moves to “{otro}”."),
            _ => trf!("Sus {n} sesiones pasan a «{otro}».", "Its {n} sessions move to “{otro}”."),
        };
        let d = cx.new(|cx| Dialogo::confirmar(trf!("¿Borrar «{}»?", "Delete “{}”?", w.name), texto, tr!("Borrar"), cx));
        let ruta = format!("/api/workspaces/{}", w.id);
        self.preguntar(d, Box::new(move |v, _, _, _, cx| v.borrar(ruta, |_, _, _| {}, cx)), window, cx);
    }

    pub(super) fn borrar(
        &mut self,
        ruta: String,
        despues: impl FnOnce(&mut Self, Value, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        let s = self.serv.clone();
        let t = cx.background_executor().spawn(async move { s.borrar(&ruta) });
        cx.spawn(async move |this, cx| {
            let r = t.await;
            this.update(cx, |v, cx| match r {
                Ok(r) => despues(v, r, cx),
                Err(e) => v.avisar(trf!("No se pudo: {e:#}", "That didn't work: {e:#}"), cx),
            })
            .ok();
        })
        .detach();
    }

    /// Pide una sesión al servidor (bifurcada o con otra cuenta) y la abre.
    fn traer_sesion(&mut self, ruta: String, cuerpo: Value, window: &mut Window, cx: &mut Context<Self>) {
        let s = self.serv.clone();
        let t = cx.background_executor().spawn(async move {
            let nueva: Sesion = s.pedir("POST", &ruta, cuerpo)?;
            anyhow::Ok((nueva.id, s.leer::<Estado>(crate::api::ESTADO)?))
        });
        cx.spawn_in(window, async move |this, cx| {
            let r = t.await;
            this.update_in(cx, |v, window, cx| match r {
                Ok((id, e)) => {
                    v.actualizar(e, cx);
                    v.estrenar(id, window, cx);
                }
                Err(e) => v.avisar(trf!("No se pudo abrir la sesión: {e:#}", "Couldn't open the session: {e:#}"), cx),
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn bifurcar(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.traer_sesion(format!("/api/sessions/{id}/fork"), json!({}), window, cx);
    }

    /// El servidor cambia el proceso de la sesión: hay que volver a conectarse para recibir la pantalla limpia.
    fn cambiar_proceso(&mut self, id: &str, ruta: String, cuerpo: Value, window: &mut Window, cx: &mut Context<Self>) {
        let (s, id) = (self.serv.clone(), id.to_string());
        let t = cx.background_executor().spawn(async move { s.enviar("POST", &ruta, cuerpo) });
        cx.spawn_in(window, async move |this, cx| {
            let r = t.await;
            this.update_in(cx, |v, window, cx| {
                if let Err(e) = r {
                    return v.avisar(trf!("No se pudo: {e:#}", "That didn't work: {e:#}"), cx);
                }
                v.abiertas.remove(&id);
                v.chats.remove(&id);
                if v.elegida.as_ref() == Some(&id) {
                    v.elegir(id, window, cx);
                }
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn reiniciar(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(s) = self.una(id) else { return };
        let (ruta, id) = (format!("/api/sessions/{id}/restart"), id.to_string());
        if s.state != "working" {
            return self.cambiar_proceso(&id, ruta, json!({}), window, cx);
        }
        let texto = tr!("Está trabajando: se corta lo que está haciendo y después retoma la conversación.");
        let d = cx.new(|cx| Dialogo::confirmar(trf!("¿Reiniciar «{}»?", "Restart “{}”?", s.name), texto, tr!("Reiniciar"), cx));
        let hacer = move |v: &mut Self, _: String, _: bool, window: &mut Window, cx: &mut Context<Self>| {
            v.cambiar_proceso(&id, ruta, json!({}), window, cx)
        };
        self.preguntar(d, Box::new(hacer), window, cx);
    }

    /// Terminal o chat. La conversación es la misma: claude termina de un lado y la retoma del otro.
    pub(super) fn cambiar_modo(&mut self, id: &str, modo: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let (s, id, ruta) = (self.serv.clone(), id.to_string(), format!("/api/sessions/{id}/mode"));
        let t = cx
            .background_executor()
            .spawn(async move { s.enviar("POST", &ruta, json!({ "mode": modo })) });
        cx.spawn_in(window, async move |this, cx| {
            let r = t.await;
            this.update_in(cx, |v, window, cx| {
                if let Err(e) = r {
                    return v.avisar(trf!("No se pudo cambiar: {e:#}", "Couldn't change it: {e:#}"), cx);
                }
                // Se anota acá sin esperar el aviso del servidor: si no, por un instante se abriría lo que ya no va.
                let mut e = v.estado.clone();
                if let Some(s) = e.sessions.iter_mut().find(|s| s.id == id) {
                    s.mode = modo.into();
                }
                v.actualizar(e, cx);
                if v.elegida.as_ref() == Some(&id) {
                    v.elegir(id, window, cx);
                }
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn cerrar_sesion(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(s) = self.una(id) else { return };
        if s.worktree.is_none() {
            if s.alive {
                self.confirmar_cierre(&s, None, window, cx);
            } else {
                self.borrar_sesion(&s, false, "", window, cx);
            }
            return;
        }
        // Tiene un worktree propio: antes de preguntar se mira si borrarlo perdería algo.
        let serv = self.serv.clone();
        let ruta = format!("/api/sessions/{id}/worktree");
        let t = cx.background_executor().spawn(async move { serv.leer::<Pendiente>(&ruta).ok() });
        cx.spawn_in(window, async move |this, cx| {
            let p = t.await.filter(|p| p.exists);
            this.update_in(cx, |v, window, cx| v.confirmar_cierre(&s, p, window, cx)).ok();
        })
        .detach();
    }

    fn confirmar_cierre(&mut self, s: &Sesion, p: Option<Pendiente>, window: &mut Window, cx: &mut Context<Self>) {
        let extra = p.as_ref().map(|p| Extra {
            titulo: tr!("Borrar también su worktree"),
            detalle: if p.pending {
                trf!(
                    "Se pierde lo que no está subido de {}: {}, {}",
                    "Anything not pushed from {} is lost: {}, {}",
                    p.branch,
                    cuantos(p.dirty, tr!("archivo cambiado"), tr!("archivos cambiados")),
                    cuantos(p.unpushed, "commit", "commits")
                )
            } else {
                trf!("La rama {} no tiene nada pendiente", "Branch {} has nothing pending", p.branch)
            }
            .into(),
            alerta: p.pending,
        });
        let d = cx.new(|cx| {
            let d = Dialogo::confirmar(
                trf!("¿Cerrar «{}»?", "Close “{}”?", s.name),
                tr!("Se corta lo que esté corriendo."),
                tr!("Cerrar la sesión"),
                cx,
            );
            match extra {
                Some(x) => d.con(x),
                None => d,
            }
        });
        let (s, pendiente) = (s.clone(), p.is_some_and(|p| p.pending));
        let hacer = move |v: &mut Self, _: String, con_worktree: bool, window: &mut Window, cx: &mut Context<Self>| {
            let mas = match (con_worktree, pendiente) {
                (true, true) => "&worktree=remove&worktreeForce=1",
                (true, false) => "&worktree=remove",
                _ => "",
            };
            v.borrar_sesion(&s, false, mas, window, cx);
        };
        self.preguntar(d, Box::new(hacer), window, cx);
    }

    fn borrar_sesion(&mut self, s: &Sesion, forzar: bool, mas: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let (serv, s) = (self.serv.clone(), s.clone());
        let ruta = format!("/api/sessions/{}?force={}{mas}", s.id, forzar as u8);
        // Al cerrar la que se mira se pasa a la de al lado, no a una pantalla vacía.
        let ids: Vec<String> = if self.en_grilla() {
            self.acomodo.celdas.clone()
        } else {
            self.pestanas().iter().map(|s| s.id.clone()).collect()
        };
        let vecina = ids
            .iter()
            .position(|i| *i == s.id)
            .and_then(|i| ids.get(i + 1).or(ids.get(i.checked_sub(1)?)).cloned());
        let t = cx.background_executor().spawn(async move { serv.borrar(&ruta) });
        cx.spawn_in(window, async move |this, cx| {
            let r = t.await;
            this.update_in(cx, |v, window, cx| match r {
                Ok(r) => {
                    let miraba = v.elegida.as_ref() == Some(&s.id);
                    v.abiertas.remove(&s.id);
                    v.chats.remove(&s.id);
                    v.abajo.remove(&s.id);
                    v.estado.sessions.retain(|x| x.id != s.id);
                    if miraba {
                        v.elegida = None;
                        if !v.en_sesion() {
                            v.elegida = vecina; // se está mirando otra cosa: no se la cambia
                            v.poner_derecho(cx);
                        } else if let Some(id) = vecina {
                            v.elegir(id, window, cx);
                        }
                    }
                    if r["worktree"] == "kept" {
                        let motivo = r["error"].as_str().unwrap_or_default();
                        v.avisar(
                            trf!(
                                "Se cerró la sesión pero el worktree quedó: {motivo}",
                                "The session was closed but the worktree remains: {motivo}"
                            ),
                            cx,
                        );
                    }
                    cx.notify();
                }
                // Un orquestador con cambios sin aplicar: el servidor pide que se confirme aparte.
                Err(e) if !forzar && ["sin aplicar", "unapplied"].iter().any(|x| e.to_string().contains(x)) => {
                    let d =
                        cx.new(|cx| Dialogo::confirmar(tr!("¿Cerrar y descartar los cambios?"), format!("{e:#}."), tr!("Descartar"), cx));
                    let hacer = move |v: &mut Self, _: String, _: bool, window: &mut Window, cx: &mut Context<Self>| {
                        v.borrar_sesion(&s, true, mas, window, cx)
                    };
                    v.preguntar(d, Box::new(hacer), window, cx);
                }
                Err(e) => v.avisar(trf!("No se pudo cerrar: {e:#}", "Couldn't close it: {e:#}"), cx),
            })
            .ok();
        })
        .detach();
    }

    // ---------------------------------------------------------------- la terminal de abajo

    pub(super) fn alternar_abajo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(s) = self.sesion().cloned() else { return };
        // Desde otra vista, el atajo es para verla.
        if !self.en_sesion() {
            self.ver_sesion(window, cx);
        } else if self.abajo_vista.remove(&s.id) {
            if let Some(f) = self.foco_principal(cx) {
                window.focus(&f, cx);
            }
            return cx.notify();
        }
        if !self.abajo.contains_key(&s.id) {
            let t = cx.new(|cx| Terminal::local(s.cwd.clone(), cx));
            self.atender_toques(&t, &s.id, window, cx);
            let id = s.id.clone();
            cx.subscribe_in(&t, window, move |v, _, _: &Fin, window, cx| v.terminar_abajo(&id, window, cx))
                .detach();
            self.abajo.insert(s.id.clone(), t);
        }
        window.focus(&self.abajo[&s.id].focus_handle(cx), cx);
        self.abajo_vista.insert(s.id);
        cx.notify();
    }

    pub(super) fn terminar_abajo(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let tenia = self.abajo.remove(id).is_some_and(|t| t.focus_handle(cx).is_focused(window));
        self.abajo_vista.remove(id);
        if tenia && let Some(f) = self.foco_principal(cx) {
            window.focus(&f, cx);
        }
        cx.notify();
    }
}
