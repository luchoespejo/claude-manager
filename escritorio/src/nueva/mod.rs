//! Sesión nueva. A la izquierda, dónde: una carpeta en uso, cualquier otra del disco o una conversación para retomar.
//! A la derecha, cómo: la cuenta y el workspace salen de la carpeta elegida, y todo se puede cambiar.
pub mod encargo;
mod lecturas;
mod listas;
mod vista;

use std::time::Duration;

use gpui::{AppContext, Context, Entity, EventEmitter, FocusHandle, KeyDownEvent, ScrollHandle, SharedString, Window};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use self::listas::{Conocida, buscar, hijas_de, mas_cercana, partir, unir};
pub use self::{encargo::Encargo, listas::conocidas};
use crate::{
    api::{Cuenta, Plan, Servidor, Workspace},
    campo::{Cambio, Campo},
    deslizador::Deslizador,
    escrito::editor::Editor,
    medida::med,
    modelos::Catalogo,
    selector::{Elegido, Opcion, Selector},
    sistema,
    tema::{Tema, color},
    ventana::corta,
};

const RECIENTES: usize = 8;
const PAGINA: usize = 20; // conversaciones que manda el servidor por pedido
const OTRO: &str = "__otro";

pub enum Pedido {
    /// `ruta` es a dónde se manda; `recordar`, con qué nombre guardar la carpeta elegida.
    Crear {
        ruta: String,
        sesion: Value,
        jira: Option<Value>,
        recordar: Option<String>,
    },
    Cerrar,
}

/// Lo que se recuerda de una vez a la otra: son formas de trabajar, no decisiones de cada sesión.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Costumbre {
    pub arranque: String,
    pub completa: bool,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Carpetas {
    dirs: Vec<String>,
}

#[derive(Clone, Default, Deserialize)]
#[serde(default)]
struct Chat {
    id: String,
    title: String,
    name: String,
    path: String,
    profile: String,
    at: i64,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Repo {
    exists: bool,
    #[serde(rename = "isGit")]
    repo: bool,
    branch: String,
    detached: bool,
    dirty: usize,
    base: String,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct CuentaJira {
    id: String,
    name: String,
}

#[derive(Clone, Copy, PartialEq)]
enum Vista {
    EnUso,
    Explorar,
    Chats,
}

#[derive(Clone, Copy, PartialEq)]
enum Llave {
    Worktree,
    Completa,
    Permiso,
}

pub struct Nueva {
    serv: Servidor,
    vista: Vista,
    pub buscador: Entity<Campo>,
    cuentas: Vec<Cuenta>,
    workspaces: Vec<Workspace>,
    conocidas: Vec<Conocida>, // la primera es la de la sesión actual
    recientes: Vec<String>,   // usadas antes, hoy sin sesión
    vecinas: Vec<String>,     // proyectos sin sesión, al lado de los conocidos
    lugar: String,            // la carpeta que se está explorando
    hijas: Vec<String>,
    inicio: String, // donde empieza Explorar (ajuste «carpeta por defecto»)
    chats: Option<Vec<Chat>>,
    carpeta_nueva: Option<Entity<Campo>>,
    rollo: ScrollHandle,
    rollo_como: ScrollHandle, // el del formulario

    carpeta: String, // la elegida
    chat: Option<Chat>,
    existe: bool,
    rama: Option<String>, // Some si es un repo
    sucia: bool,          // tiene cambios sin commitear
    previas: usize,
    consulta: usize, // descarta respuestas de una carpeta que ya no es la elegida

    tipo: Entity<Selector>,
    nombre: Entity<Campo>,
    cuenta: Entity<Selector>,
    cuenta_fija: Option<String>, // la eligió la persona: ya no sigue a la carpeta
    workspace: Entity<Selector>,
    ws_fijo: bool,
    modelo: Entity<Selector>,
    modelo_otro: Entity<Campo>,
    esfuerzo: Entity<Deslizador>,
    con_esfuerzo: bool, // el modelo elegido deja regularlo
    esfuerzo_base: SharedString,
    catalogo: Catalogo,
    catalogo_de: String,
    arranque: Entity<Selector>,
    completa: bool,
    permiso: bool, // nunca se recuerda: es una decisión por sesión
    worktree: bool,
    llaves: [FocusHandle; 3],
    jira: Entity<Campo>,
    jira_cuenta: Option<Entity<Selector>>, // None: no hay cuentas de Jira
    encargo: Option<Encargo>,
    mensaje: Entity<Editor>, // el primero, si es un encargo
    ramas: Entity<Selector>, // qué hacer con la rama, si el encargo es una tarjeta
    rama_nueva: Entity<Campo>,
    base: Entity<Campo>,

    pub creando: bool,
    pub error: Option<SharedString>,
    falta_nombre: bool, // marca el campo
}
impl EventEmitter<Pedido> for Nueva {}

impl Nueva {
    #[expect(clippy::too_many_arguments, reason = "son los datos con los que arranca el formulario")]
    pub fn new(
        serv: Servidor,
        cuentas: Vec<Cuenta>,
        workspaces: Vec<Workspace>,
        conocidas: Vec<Conocida>,
        ws_fijo: Option<String>,
        costumbre: Costumbre,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let apagado = cx.global::<Tema>().apagado;
        let de_ws = workspaces
            .iter()
            .map(|w| Opcion::new(&w.id, &w.name).color(color(&w.color, apagado)))
            .collect();
        let tipos = vec![
            Opcion::new("claude", "Claude"),
            Opcion::new("shell", "Terminal").detalle(tr!("Una consola común, sin Claude")),
        ];
        let arranques = vec![
            Opcion::new("", tr!("Completo")).detalle(tr!("Con todos tus MCP, plugins y skills")),
            Opcion::new("lean", tr!("Liviano")).detalle(tr!("Conecta los MCP de a uno: para cuando arranca pesado")),
            Opcion::new("diagnostic", tr!("Diagnóstico"))
                .detalle(tr!("Sin plugins, skills, hooks ni MCP: para saber si un fallo viene de ahí")),
        ];
        let campo = |guia: &'static str, cx: &mut Context<Self>| cx.new(|cx| Campo::new(guia, cx));
        let selector = |o: Vec<Opcion>, v: &str, cx: &mut Context<Self>| cx.new(|cx| Selector::new(o, v, cx));
        let mut n = Self {
            serv,
            vista: Vista::EnUso,
            buscador: campo(tr!("Buscá un proyecto o escribí una ruta"), cx),
            nombre: campo(tr!("El de la carpeta"), cx),
            modelo_otro: campo("claude-…", cx),
            jira: campo("PROY-123", cx),
            tipo: selector(tipos, "claude", cx),
            cuenta: selector(vec![Opcion::new("", tr!("Sin cuentas"))], "", cx),
            workspace: selector(de_ws, ws_fijo.as_deref().unwrap_or_default(), cx),
            modelo: selector(vec![Opcion::new("", tr!("Por defecto"))], "", cx),
            esfuerzo: cx.new(Deslizador::new),
            con_esfuerzo: false,
            esfuerzo_base: SharedString::default(),
            arranque: selector(arranques, &costumbre.arranque, cx),
            cuentas,
            workspaces,
            conocidas,
            recientes: vec![],
            vecinas: vec![],
            lugar: "~".into(),
            hijas: vec![],
            inicio: String::new(),
            chats: None,
            carpeta_nueva: None,
            rollo: ScrollHandle::new(),
            rollo_como: ScrollHandle::new(),
            carpeta: String::new(),
            chat: None,
            existe: true,
            rama: None,
            sucia: false,
            previas: 0,
            consulta: 0,
            cuenta_fija: None,
            ws_fijo: ws_fijo.is_some(),
            catalogo: Catalogo::default(),
            catalogo_de: String::new(),
            completa: costumbre.completa,
            permiso: false,
            worktree: false,
            llaves: [cx.focus_handle(), cx.focus_handle(), cx.focus_handle()],
            jira_cuenta: None,
            encargo: None,
            mensaje: cx.new(|cx| Editor::new(tr!("Qué tiene que hacer"), cx).de_renglones(Some(med(280.)))),
            ramas: selector(vec![Opcion::new("sigue", tr!("Seguir en la rama actual"))], "sigue", cx),
            rama_nueva: campo(tr!("Nombre de la rama"), cx),
            base: campo(tr!("La actual"), cx),
            creando: false,
            error: None,
            falta_nombre: false,
        };
        cx.subscribe(&n.buscador, |n: &mut Self, _, _: &Cambio, cx| n.escribio(cx)).detach();
        for c in [&n.nombre, &n.modelo_otro, &n.jira, &n.rama_nueva, &n.base] {
            cx.subscribe(c, |n: &mut Self, _, _: &Cambio, cx| {
                n.error = None;
                n.falta_nombre = false;
                cx.notify();
            })
            .detach();
        }
        for s in [&n.tipo, &n.cuenta, &n.workspace, &n.modelo, &n.arranque, &n.ramas] {
            cx.subscribe_in(s, window, Self::eligio).detach();
        }
        n.poner_cuentas(&[], cx);
        n.poner_esfuerzos(cx);
        let primera = n.conocidas.first().map_or("~".into(), |c| c.ruta.clone());
        n.elegir(primera, cx);
        n.leer_vecinas(cx);
        n.leer_planes(cx);
        n.leer_jira(cx);
        n.leer_inicio(cx);
        n.leer_recientes(cx);
        n
    }

    fn poner_cuentas(&mut self, planes: &[Plan], cx: &mut Context<Self>) {
        let apagado = cx.global::<Tema>().apagado;
        let mut o = vec![];
        for (i, c) in self.cuentas.iter().enumerate() {
            let p = planes.get(i);
            let detalle = p.map(|p| {
                [p.plan.as_str(), p.email.as_str()]
                    .iter()
                    .filter(|x| !x.is_empty())
                    .copied()
                    .collect::<Vec<_>>()
            });
            let detalle = detalle.unwrap_or_default().join(" · ");
            o.push(Opcion::new(&c.name, c.nombre()).color(color(&c.color, apagado)).detalle(&detalle));
        }
        if !o.is_empty() {
            self.cuenta.update(cx, |s, cx| s.reemplazar(o, cx));
        }
    }

    fn eligio(&mut self, s: &Entity<Selector>, e: &Elegido, window: &mut Window, cx: &mut Context<Self>) {
        self.error = None;
        if *s == self.cuenta {
            self.cuenta_fija = Some(self.cuenta.read(cx).valor().to_string());
            self.leer_modelos(cx);
        } else if *s == self.workspace {
            self.ws_fijo = true;
        } else if *s == self.modelo {
            self.poner_esfuerzos(cx);
        }
        if *s == self.modelo && self.modelo.read(cx).valor() == OTRO {
            let foco = self.modelo_otro.read(cx).foco.clone();
            window.focus(&foco, cx);
        } else if e.con_mouse {
            let foco = self.buscador.read(cx).foco.clone();
            window.focus(&foco, cx); // se sigue escribiendo donde se estaba
        }
        cx.notify();
    }

    // ---------------------------------------------------------------- dónde

    fn escribio(&mut self, cx: &mut Context<Self>) {
        self.error = None;
        let texto = self.buscador.read(cx).texto().to_string();
        if self.vista != Vista::Chats {
            if let Some((madre, _)) = partir(&texto) {
                self.vista = Vista::Explorar;
                self.guiar(cx);
                let madre = if madre.len() > 1 { madre.trim_end_matches('/') } else { madre };
                if madre != self.lugar {
                    self.ir_a(madre.to_string(), cx);
                }
                self.elegir(
                    if texto.len() > 1 {
                        texto.trim_end_matches('/').to_string()
                    } else {
                        texto.clone()
                    },
                    cx,
                );
            }
            // Lo primero que coincide queda elegido, así alcanza con escribir y dar Enter.
            let resto = self.filtro(cx);
            if !resto.is_empty()
                && let Some(r) = self.rutas(cx).into_iter().next()
            {
                self.elegir(r, cx);
            }
        }
        self.primer_chat(cx);
        self.rollo.scroll_to_item(0);
        cx.notify();
    }

    /// Lo que filtra la lista: el último tramo si se está escribiendo una ruta.
    fn filtro(&self, cx: &Context<Self>) -> String {
        let texto = self.buscador.read(cx).texto();
        match partir(texto) {
            Some((_, resto)) if self.vista == Vista::Explorar => resto.to_string(),
            _ => texto.to_string(),
        }
    }

    fn rutas(&self, cx: &Context<Self>) -> Vec<String> {
        let f = self.filtro(cx);
        match self.vista {
            Vista::EnUso => {
                let otras = self.vecinas.iter().filter(|v| !self.recientes.contains(v));
                let otras: Vec<String> = self.recientes.iter().chain(otras).cloned().collect();
                let mut v = buscar(&f, &self.conocidas, &otras);
                if f.trim().is_empty() {
                    v.extend(self.recientes.iter().take(RECIENTES).cloned());
                }
                v
            }
            Vista::Explorar => hijas_de(&self.lugar, &f, &self.hijas),
            Vista::Chats => vec![],
        }
    }

    fn chats_visibles(&self, cx: &Context<Self>) -> Vec<Chat> {
        let f = self.filtro(cx).to_lowercase();
        let palabras: Vec<&str> = f.split_whitespace().collect();
        let coincide = |c: &&Chat| {
            let todo = format!("{} {} {}", c.title, c.name, c.path).to_lowercase();
            palabras.iter().all(|p| todo.contains(p))
        };
        let mut v: Vec<Chat> = self.chats.iter().flatten().filter(coincide).cloned().collect();
        v.sort_by_key(|c| c.path.to_lowercase() != f); // las de la carpeta exacta, antes que las de otra que empieza igual
        v
    }

    /// En Retomar siempre hay una conversación elegida: si no, el botón crearía una sesión nueva sin que se note.
    fn primer_chat(&mut self, cx: &mut Context<Self>) {
        if self.vista != Vista::Chats {
            return;
        }
        let v = self.chats_visibles(cx);
        let sigue = v.iter().any(|c| self.chat.as_ref().is_some_and(|x| x.id == c.id));
        if !sigue && let Some(c) = v.into_iter().next() {
            self.elegir_chat(c, cx);
        }
    }

    fn guiar(&self, cx: &mut Context<Self>) {
        let guia = match self.vista {
            Vista::Chats => tr!("Buscá una conversación o su carpeta"),
            Vista::Explorar => tr!("Filtrá esta carpeta o escribí una ruta"),
            Vista::EnUso => tr!("Buscá un proyecto o escribí una ruta"),
        };
        self.buscador.update(cx, |b, cx| b.guiar(guia, cx));
    }

    fn ver(&mut self, v: Vista, cx: &mut Context<Self>) {
        self.vista = v;
        self.carpeta_nueva = None;
        self.buscador.update(cx, |b, cx| b.poner(String::new(), cx));
        self.rollo.scroll_to_item(0);
        self.guiar(cx);
        match self.chats {
            None if v == Vista::Chats => self.leer_chats(cx),
            _ => self.primer_chat(cx),
        }
        if v != Vista::Chats && self.chat.is_some() {
            let c = self.carpeta.clone();
            self.elegir(c, cx);
        }
        cx.notify();
    }

    /// Abre ya parada en esa carpeta, aunque ninguna sesión la use.
    pub fn en(&mut self, ruta: &str, cx: &mut Context<Self>) {
        self.elegir(corta(ruta), cx);
    }

    /// Abre mostrando las conversaciones de esa carpeta.
    pub fn retomar(&mut self, ruta: &str, cx: &mut Context<Self>) {
        self.ver(Vista::Chats, cx);
        self.buscador.update(cx, |b, cx| b.poner(corta(ruta), cx));
    }

    /// Fija la cuenta: la eligió la persona, no sale de la carpeta.
    pub fn con_cuenta(&mut self, cuenta: &str, cx: &mut Context<Self>) {
        self.cuenta.update(cx, |s, cx| s.poner(cuenta, cx));
        self.cuenta_fija = Some(cuenta.into());
        self.leer_modelos(cx);
    }

    pub fn encargar(&mut self, e: Encargo, cx: &mut Context<Self>) {
        self.nombre.update(cx, |c, cx| c.poner(e.nombre.clone(), cx));
        self.mensaje.update(cx, |m, cx| m.cargar(e.mensaje.clone(), cx));
        if let Some(t) = &e.tarjeta {
            self.rama_nueva.update(cx, |c, cx| c.poner(t.rama.clone(), cx));
        }
        if !e.cuenta.is_empty() {
            self.con_cuenta(&e.cuenta, cx);
        }
        let carpeta = e.carpeta.clone();
        self.encargo = Some(e);
        if carpeta.is_empty() {
            self.consultar(cx);
        } else {
            self.en(&carpeta, cx);
        }
        self.poner_modelos(cx);
    }

    fn tarjeta(&self) -> Option<&encargo::Tarjeta> {
        self.encargo.as_ref()?.tarjeta.as_ref()
    }

    /// Qué se puede hacer con la rama en la carpeta elegida. Crear una con cambios sin guardar se los llevaría puestos.
    fn poner_ramas(&mut self, cx: &mut Context<Self>) {
        let Some(t) = self.tarjeta() else { return };
        let (clave, sugerida) = (t.clave.to_lowercase(), t.rama.clone());
        let actual = self.rama.clone();
        let ya_es = actual.as_ref().is_some_and(|r| r.to_lowercase().contains(&clave));
        let mut o = vec![match &actual {
            Some(r) if !r.is_empty() => Opcion::new("sigue", &trf!("Seguir en {r}", "Stay on {r}")),
            Some(_) => Opcion::new("sigue", tr!("Seguir como está")),
            None => Opcion::new("sigue", tr!("Sin rama: no es un repositorio")),
        }];
        if actual.is_some() && !self.sucia {
            o.push(Opcion::new("nueva", tr!("Crear una rama")).detalle(&sugerida));
        }
        let va = if ya_es || o.len() == 1 { "sigue" } else { "nueva" };
        self.ramas.update(cx, |s, cx| {
            s.reemplazar(o, cx);
            s.poner(va, cx);
        });
    }

    fn con_rama_nueva(&self, cx: &Context<Self>) -> bool {
        self.tarjeta().is_some() && self.ramas.read(cx).valor() == "nueva"
    }

    /// Muestra lo que hay adentro de una carpeta.
    fn ir_a(&mut self, lugar: String, cx: &mut Context<Self>) {
        self.lugar = lugar.clone();
        self.hijas.clear();
        self.carpeta_nueva = None;
        self.traer(
            move |s| Some((s.leer_con::<Carpetas>("/api/dirs", &[("path", &lugar)]).unwrap_or_default(), lugar)),
            |n, (c, lugar), cx| {
                if n.lugar == lugar {
                    n.hijas = c.dirs;
                    // Se escribió antes de que llegara la lista: recién ahora se sabe cuál coincide.
                    if n.vista == Vista::Explorar
                        && !n.filtro(cx).is_empty()
                        && let Some(r) = n.rutas(cx).into_iter().next()
                    {
                        n.elegir(r, cx);
                    }
                }
            },
            cx,
        );
    }

    /// Entra a una carpeta: queda elegida y se ve lo que tiene adentro.
    fn entrar(&mut self, ruta: String, cx: &mut Context<Self>) {
        self.vista = Vista::Explorar;
        self.guiar(cx);
        self.buscador.update(cx, |b, cx| b.poner(String::new(), cx));
        self.elegir(ruta.clone(), cx);
        self.ir_a(ruta, cx);
        self.rollo.scroll_to_item(0);
        cx.notify();
    }

    fn elegir(&mut self, ruta: String, cx: &mut Context<Self>) {
        self.chat = None;
        self.carpeta = ruta;
        self.error = None;
        let (ws, cuenta) = self.destino();
        self.seguir(ws, cuenta, cx);
        self.consultar(cx);
    }

    fn elegir_chat(&mut self, c: Chat, cx: &mut Context<Self>) {
        self.elegir(c.path.clone(), cx);
        self.worktree = false;
        self.tipo.update(cx, |s, cx| s.poner("claude", cx));
        let cuenta = c.profile.clone(); // la conversación vive en la carpeta de su cuenta: con otra no se puede retomar
        self.cuenta.update(cx, |s, cx| s.poner(&cuenta, cx));
        self.leer_modelos(cx);
        self.chat = Some(c);
        cx.notify();
    }

    /// Lo que corresponde a la carpeta elegida según lo que ya se usa ahí o cerca.
    fn destino(&self) -> (String, String) {
        let cerca = mas_cercana(&self.carpeta, &self.conocidas);
        (
            cerca
                .map(|c| c.workspace.clone())
                .or_else(|| self.workspaces.first().map(|w| w.id.clone()))
                .unwrap_or_default(),
            cerca
                .map(|c| c.cuenta.clone())
                .or_else(|| self.cuentas.first().map(|c| c.name.clone()))
                .unwrap_or_default(),
        )
    }

    fn seguir(&mut self, ws: String, cuenta: String, cx: &mut Context<Self>) {
        if !self.ws_fijo {
            self.workspace.update(cx, |s, cx| s.poner(&ws, cx));
        }
        let cuenta = self.cuenta_fija.clone().unwrap_or(cuenta);
        self.cuenta.update(cx, |s, cx| s.poner(&cuenta, cx));
        self.leer_modelos(cx);
    }

    /// Si la carpeta es un repo y cuántas conversaciones tiene. Espera un momento: recorriendo la lista con las flechas no
    /// hace falta preguntar por cada una.
    fn consultar(&mut self, cx: &mut Context<Self>) {
        self.consulta += 1;
        self.existe = true;
        self.rama = None;
        self.previas = 0;
        let (esta, serv, ruta) = (self.consulta, self.serv.clone(), self.carpeta.clone());
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(120)).await;
            if this.read_with(cx, |n, _| n.consulta != esta).unwrap_or(true) {
                return;
            }
            let t = cx.background_executor().spawn(async move {
                let repo = serv.leer_con::<Repo>("/api/inspect", &[("cwd", &ruta)]);
                // Si no contesta no se sabe, y no es motivo para decir que la carpeta no está.
                let existe = repo.as_ref().map_or(true, |r| r.exists);
                let repo = repo.unwrap_or_default();
                let chats = serv.leer_con::<Vec<Chat>>("/api/m/chats", &[("cwd", &ruta)]).unwrap_or_default();
                (existe, repo, chats.len())
            });
            let (existe, repo, previas) = t.await;
            this.update(cx, |n, cx| {
                if n.consulta == esta {
                    n.existe = existe;
                    n.sucia = repo.dirty > 0;
                    n.rama = repo.repo.then_some(if repo.detached { String::new() } else { repo.branch });
                    n.base.update(cx, |b, cx| b.poner(repo.base, cx));
                    n.poner_ramas(cx);
                    n.worktree &= n.rama.is_some();
                    n.previas = previas;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    fn crear_carpeta(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let campo = cx.new(|cx| Campo::new(tr!("Nombre de la carpeta nueva"), cx));
        let foco = campo.read(cx).foco.clone();
        window.focus(&foco, cx);
        self.carpeta_nueva = Some(campo);
        self.rollo.scroll_to_item(0);
        cx.notify();
    }

    fn confirmar_carpeta(&mut self, nombre: String, window: &mut Window, cx: &mut Context<Self>) {
        let (serv, madre) = (self.serv.clone(), self.lugar.clone());
        let cuerpo = json!({"parent": madre, "name": nombre});
        let t = cx
            .background_executor()
            .spawn(async move { serv.enviar("POST", "/api/mkdir", cuerpo) });
        cx.spawn_in(window, async move |this, cx| {
            let r = t.await;
            this.update_in(cx, |n, window, cx| match r {
                Ok(()) => {
                    n.entrar(unir(&madre, nombre.trim()), cx);
                    let foco = n.buscador.read(cx).foco.clone();
                    window.focus(&foco, cx);
                }
                Err(e) => {
                    n.error = Some(trf!("No se pudo crear la carpeta: {e:#}", "Couldn't create the folder: {e:#}").into());
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    fn fijar_inicio(&mut self, cx: &mut Context<Self>) {
        let lugar = self.lugar.clone();
        self.traer(
            move |s| {
                s.enviar("PUT", "/api/settings", json!({"defaultCwd": lugar})).ok()?;
                Some(lugar)
            },
            |n, lugar, _| n.inicio = lugar,
            cx,
        );
    }

    // ---------------------------------------------------------------- cómo

    fn leer_modelos(&mut self, cx: &mut Context<Self>) {
        let cuenta = self.cuenta.read(cx).valor().to_string();
        if cuenta == self.catalogo_de || cuenta.is_empty() {
            return;
        }
        self.catalogo_de = cuenta.clone();
        self.traer(
            move |s| {
                Some((
                    s.leer::<Catalogo>(&format!("/api/profiles/{cuenta}/models")).unwrap_or_default(),
                    cuenta,
                ))
            },
            |n, (c, cuenta), cx| {
                if n.catalogo_de == cuenta {
                    n.catalogo = c;
                    n.poner_modelos(cx);
                }
            },
            cx,
        );
    }

    fn poner_modelos(&mut self, cx: &mut Context<Self>) {
        let mut o = self.catalogo.opciones();
        o.push(Opcion::new(OTRO, tr!("Otro…")).detalle(tr!("Escribir el nombre completo")));
        // Un encargo puede traer su modelo, y la lista de la cuenta llega después.
        let pedido = self.encargo.as_ref().map(|e| e.modelo.clone()).filter(|m| !m.is_empty());
        let conocido = pedido.as_ref().is_some_and(|m| o.iter().any(|x| x.valor == *m));
        self.modelo.update(cx, |s, cx| {
            s.reemplazar(o, cx);
            if let Some(m) = &pedido {
                s.poner(if conocido { m } else { OTRO }, cx);
            }
        });
        if let Some(m) = pedido.filter(|_| !conocido) {
            self.modelo_otro.update(cx, |c, cx| c.poner(m, cx));
        }
        self.poner_esfuerzos(cx);
    }

    fn poner_esfuerzos(&mut self, cx: &mut Context<Self>) {
        let e = self.catalogo.esfuerzos(self.modelo.read(cx).valor());
        (self.con_esfuerzo, self.esfuerzo_base) = (e.regulable, e.base);
        let pedido = self.encargo.as_ref().map(|e| e.esfuerzo.clone()).filter(|x| !x.is_empty());
        self.esfuerzo.update(cx, |s, cx| match pedido {
            Some(p) => s.poner(e.paradas, &p, cx),
            None => s.reemplazar(e.paradas, cx),
        });
    }

    fn alternar(&mut self, l: Llave, cx: &mut Context<Self>) {
        match l {
            Llave::Worktree => self.worktree = !self.worktree,
            Llave::Completa => self.completa = !self.completa,
            Llave::Permiso => self.permiso = !self.permiso,
        }
        self.error = None;
        self.falta_nombre = false;
        cx.notify();
    }

    fn es_shell(&self, cx: &Context<Self>) -> bool {
        self.chat.is_none() && self.tipo.read(cx).valor() == "shell"
    }

    fn con_worktree(&self) -> bool {
        self.worktree && self.rama.is_some() && self.chat.is_none()
    }

    fn modelo_elegido(&self, cx: &Context<Self>) -> String {
        match self.modelo.read(cx).valor() {
            OTRO => self.modelo_otro.read(cx).texto().trim().to_string(),
            m => m.to_string(),
        }
    }

    fn esfuerzo_elegido(&self, cx: &Context<Self>) -> String {
        let e = self.esfuerzo.read(cx).valor();
        if self.con_esfuerzo { e.into() } else { String::new() }
    }

    fn crear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.creando {
            return; // un doble Enter no crea dos sesiones
        }
        // Lo que se ve en Retomar es lo que se retoma: con la lista vacía no se crea una sesión nueva sin avisar.
        let elegido = self.chat.as_ref().map(|c| c.id.clone());
        if self.vista == Vista::Chats && !self.chats_visibles(cx).iter().any(|c| Some(&c.id) == elegido.as_ref()) {
            self.error = Some(tr!("No hay ninguna conversación elegida para retomar.").into());
            cx.notify();
            return;
        }
        let nombre = self.nombre.read(cx).texto().trim().to_string();
        if self.con_worktree() && nombre.is_empty() {
            self.falta_nombre = true;
            self.error = Some(tr!("Con worktree el nombre es obligatorio: lo usan la carpeta y la rama.").into());
            let foco = self.nombre.read(cx).foco.clone();
            window.focus(&foco, cx);
            cx.notify();
            return;
        }
        if let Some(e) = &self.encargo {
            let mensaje = self.mensaje.read(cx).texto().trim().to_string();
            let rama = self.rama_nueva.read(cx).texto().trim().to_string();
            let falta = match () {
                _ if mensaje.is_empty() => tr!("Falta el primer mensaje."),
                _ if self.con_rama_nueva(cx) && rama.is_empty() => tr!("Falta el nombre de la rama."),
                _ => "",
            };
            if !falta.is_empty() {
                self.error = Some(falta.into());
                cx.notify();
                return;
            }
            let base = self.base.read(cx).texto().trim().to_string();
            let sesion = e.cuerpo(encargo::Elegido {
                workspace: self.workspace.read(cx).valor().into(),
                carpeta: self.carpeta.clone(),
                cuenta: self.cuenta.read(cx).valor().into(),
                nombre,
                modelo: self.modelo_elegido(cx),
                esfuerzo: self.esfuerzo_elegido(cx),
                mensaje,
                rama: self.con_rama_nueva(cx).then_some((rama, base)),
            });
            cx.emit(Pedido::Crear {
                ruta: e.ruta.clone(),
                sesion,
                jira: None,
                recordar: Some(e.clave.clone()),
            });
            (self.creando, self.error) = (true, None);
            cx.notify();
            return;
        }
        let clave = self.jira.read(cx).texto().trim().to_uppercase();
        if self.jira_cuenta.is_some() && !clave.is_empty() && !es_clave(&clave) {
            self.error = Some(
                trf!(
                    "«{clave}» no parece una tarjeta de Jira. El formato es PROY-123.",
                    "“{clave}” doesn't look like a Jira issue. The format is PROJ-123."
                )
                .into(),
            );
            cx.notify();
            return;
        }
        let shell = self.es_shell(cx);
        let mut sesion = json!({
            "workspace": self.workspace.read(cx).valor(),
            "cwd": self.carpeta,
            "profile": self.cuenta.read(cx).valor(),
            "kind": if shell { "shell" } else { "claude" },
            "name": nombre,
            "worktree": self.con_worktree(),
        });
        if !shell {
            sesion["model"] = self.modelo_elegido(cx).into();
            sesion["effort"] = self.esfuerzo_elegido(cx).into();
            sesion["runtime"] = self.arranque.read(cx).valor().into();
            sesion["fullscreen"] = self.completa.into();
            sesion["skipPermissions"] = self.permiso.into();
        }
        if let Some(c) = &self.chat {
            sesion["resume"] = c.id.clone().into();
            if nombre.is_empty() {
                sesion["name"] = c.name.clone().into();
            }
        }
        let jira = self.jira_cuenta.as_ref().filter(|_| !clave.is_empty());
        let jira = jira.map(|s| json!({"account": s.read(cx).valor(), "key": clave}));
        self.creando = true;
        self.error = None;
        cx.emit(Pedido::Crear {
            ruta: "/api/sessions".into(),
            sesion,
            jira,
            recordar: None,
        });
        cx.notify();
    }

    // ---------------------------------------------------------------- teclado

    /// Los controles en el orden en que se ven, para Tab, y en qué grupo del formulario está cada uno.
    fn focos(&self, cx: &Context<Self>) -> Vec<(usize, FocusHandle)> {
        let shell = self.es_shell(cx);
        let mut f = vec![(0, self.buscador.read(cx).foco.clone())];
        if self.encargo.is_some() {
            f.push((1, self.nombre.read(cx).foco.clone()));
            f.push((1, self.workspace.read(cx).foco.clone()));
            f.push((1, self.cuenta.read(cx).foco.clone()));
            if self.tarjeta().is_none() {
                f.push((2, self.modelo.read(cx).foco.clone()));
                if self.con_esfuerzo {
                    f.push((2, self.esfuerzo.read(cx).foco.clone()));
                }
            } else {
                f.push((2, self.ramas.read(cx).foco.clone()));
                if self.con_rama_nueva(cx) {
                    f.push((2, self.rama_nueva.read(cx).foco.clone()));
                    f.push((2, self.base.read(cx).foco.clone()));
                }
            }
            f.push((3, self.mensaje.read(cx).foco.clone()));
            return f;
        }
        if self.chat.is_none() {
            f.push((1, self.tipo.read(cx).foco.clone()));
        }
        f.push((1, self.nombre.read(cx).foco.clone()));
        f.push((1, self.workspace.read(cx).foco.clone()));
        if self.chat.is_none() {
            f.push((1, self.cuenta.read(cx).foco.clone()));
        }
        if !shell {
            f.push((2, self.modelo.read(cx).foco.clone()));
            if self.modelo.read(cx).valor() == OTRO {
                f.push((2, self.modelo_otro.read(cx).foco.clone()));
            }
            if self.con_esfuerzo {
                f.push((2, self.esfuerzo.read(cx).foco.clone()));
            }
            f.push((2, self.arranque.read(cx).foco.clone()));
        }
        if !shell {
            f.push((3, self.llaves[Llave::Completa as usize].clone()));
            f.push((3, self.llaves[Llave::Permiso as usize].clone()));
        }
        if self.rama.is_some() && self.chat.is_none() {
            f.push((3, self.llaves[Llave::Worktree as usize].clone()));
        }
        if let Some(j) = &self.jira_cuenta {
            f.push((4, self.jira.read(cx).foco.clone()));
            if j.read(cx).cuantas() > 1 {
                f.push((4, j.read(cx).foco.clone()));
            }
        }
        f
    }

    /// Un encargo es siempre una conversación nueva: no hay nada que retomar.
    fn vistas(&self) -> &'static [Vista] {
        match self.encargo {
            Some(_) => &[Vista::EnUso, Vista::Explorar],
            None => &[Vista::EnUso, Vista::Explorar, Vista::Chats],
        }
    }

    fn mover(&mut self, abajo: bool, cx: &mut Context<Self>) {
        let paso = |i: Option<usize>, n: usize| match (i, abajo) {
            (None, _) => 0,
            (Some(i), true) => (i + 1) % n,
            (Some(i), false) => (i + n - 1) % n,
        };
        if self.vista == Vista::Chats {
            let v = self.chats_visibles(cx);
            if !v.is_empty() {
                let i = paso(v.iter().position(|c| self.chat.as_ref().is_some_and(|x| x.id == c.id)), v.len());
                self.rollo.scroll_to_item(i);
                self.elegir_chat(v[i].clone(), cx);
            }
        } else {
            let v = self.rutas(cx);
            if !v.is_empty() {
                let i = paso(v.iter().position(|r| *r == self.carpeta), v.len());
                self.rollo.scroll_to_item(i);
                self.elegir(v[i].clone(), cx);
            }
        }
    }

    fn tecla(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let atras = e.keystroke.modifiers.shift;
        let en_buscador = self.buscador.read(cx).foco.is_focused(window);
        let vacio = self.buscador.read(cx).texto().is_empty();
        let creando = self.carpeta_nueva.clone().filter(|c| c.read(cx).foco.is_focused(window));
        let carpetas = self.vista != Vista::Chats;
        match (e.keystroke.key.as_str(), creando) {
            ("escape", Some(_)) => {
                self.carpeta_nueva = None;
                let foco = self.buscador.read(cx).foco.clone();
                window.focus(&foco, cx);
            }
            ("enter", Some(c)) => {
                let nombre = c.read(cx).texto().to_string();
                self.confirmar_carpeta(nombre, window, cx);
            }
            ("escape", _) => cx.emit(Pedido::Cerrar),
            ("enter", _) => {
                if self.llaves.iter().any(|f| f.is_focused(window)) {
                    // Al soltar Enter, GPUI haría clic en la llave con el foco: se lo saca antes.
                    let foco = self.buscador.read(cx).foco.clone();
                    window.focus(&foco, cx);
                }
                self.crear(window, cx);
            }
            (k @ ("down" | "up"), _) if en_buscador => self.mover(k == "down", cx),
            // Con el buscador vacío, las flechas recorren el árbol: entrar y volver.
            ("right", _) if en_buscador && vacio && carpetas => self.entrar(self.carpeta.clone(), cx),
            ("left", _) if en_buscador && vacio && self.vista == Vista::Explorar => {
                if let Some(m) = subir(&self.lugar) {
                    self.entrar(m, cx);
                }
            }
            ("tab", _) if e.keystroke.modifiers.control => {
                let v = self.vistas();
                let i = v.iter().position(|x| *x == self.vista).unwrap_or(0);
                self.ver(v[(i + if atras { v.len() - 1 } else { 1 }) % v.len()], cx);
                let foco = self.buscador.read(cx).foco.clone();
                window.focus(&foco, cx);
            }
            // Escribiendo una ruta, Tab la completa, como en una terminal.
            ("tab", _) if en_buscador && !atras && !self.filtro(cx).is_empty() && self.vista == Vista::Explorar => {
                let ruta = format!("{}/", self.carpeta);
                self.buscador.update(cx, |b, cx| b.poner(ruta, cx));
                self.escribio(cx);
            }
            ("tab", _) => {
                let f = self.focos(cx);
                let i = f.iter().position(|f| f.1.is_focused(window)).unwrap_or(0);
                let (grupo, foco) = &f[(i + if atras { f.len() - 1 } else { 1 }) % f.len()];
                window.focus(foco, cx);
                self.rollo_como.scroll_to_item(*grupo); // en una ventana baja el grupo puede estar fuera de la vista
            }
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }
}

fn subir(lugar: &str) -> Option<String> {
    match partir(lugar) {
        Some(("/", "")) => None,
        Some(("/", _)) => Some("/".into()),
        // «C:/»: sin la barra no es una carpeta.
        Some((m, h)) if m.ends_with(":/") => (!h.is_empty()).then(|| m.to_string()),
        Some((m, _)) => Some(m.trim_end_matches('/').to_string()),
        None => subir(&sistema::con_barras(&sistema::casa()?.to_string_lossy())), // de ~ se sube a /home
    }
}

/// `PROY-123`: la misma forma que exige el servidor.
fn es_clave(c: &str) -> bool {
    c.split_once('-').is_some_and(|(p, n)| {
        p.len() > 1
            && p.starts_with(|c: char| c.is_ascii_uppercase())
            && p.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
            && !n.is_empty()
            && n.chars().all(|c| c.is_ascii_digit())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reconoce_una_tarjeta() {
        assert!(es_clave("WEB-628") && es_clave("A2_B-1"));
        assert!(!es_clave("WEB628") && !es_clave("WEB-") && !es_clave("1A-3") && !es_clave("WEB-6B"));
    }

    #[test]
    fn sube_de_a_una_carpeta() {
        assert_eq!(subir("~/code/x").as_deref(), Some("~/code"));
        assert_eq!(subir("~/code").as_deref(), Some("~"));
        assert_eq!(subir("/opt").as_deref(), Some("/"));
        assert_eq!(subir("/"), None);
        assert_eq!(subir("C:/Users/x").as_deref(), Some("C:/Users"));
        assert_eq!(subir("C:/Users").as_deref(), Some("C:/"));
        assert_eq!(subir("C:/"), None);
    }
}
