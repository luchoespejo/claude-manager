//! La pestaña Git: el repo, el commit que se está armando, los cambios y la historia. Escribe solo stage, unstage y commit: el push
//! se hace en la terminal.
mod vista;

use std::{
    collections::{HashMap, HashSet},
    rc::Rc,
    time::Duration,
};

use gpui::{AppContext, Context, Entity, EventEmitter, ListAlignment, ListState, MouseDownEvent, Task, px};
use serde_json::{Value, json};

use super::{
    Pedir,
    git::{self, Archivo, Carriles, Commit, Detalle, Grafo, Grupo, Pendientes, Rama, Repo},
};
use crate::{
    api::{Resuelta, Servidor},
    campo::{Cambio, Campo},
    dialogo::Dialogo,
    escrito::{
        diferencia,
        editor::{self, Editor},
    },
    medida::med,
    menu::Item,
    tema::Tema,
    visor::Fuente,
};

const CARRILES: usize = 8; // más que estos no entran: se cortan

/// Hay que volver a leer el estado del repo.
pub struct Releer;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Seccion {
    De(Grupo),
    Sincro,
    Grafo,
}

/// Una línea de la lista. Los números son lugares en los datos.
#[derive(Clone, PartialEq, Debug)]
enum Linea {
    Titulo(Seccion, usize, bool),
    Rama(Grupo, Rama),
    Sentido(&'static str, usize),
    Suelto(bool, usize), // si es para bajar
    Filtro,
    Commit(usize),
    Detalle(usize, bool), // y si ya se leyó
    Tocado(usize),
    Nada(&'static str),
}

#[derive(Default)]
struct Historia {
    grafo: Grafo,
    carriles: Vec<Carriles>,
    ancho: usize,
    pendientes: Pendientes,
}

pub struct Cambios {
    serv: Servidor,
    sesion: String,
    cwd: String,
    repo: Option<Rc<Repo>>,
    historia: Option<Historia>,
    abierto: Option<String>, // el commit con el detalle desplegado
    detalle: Option<Detalle>,
    plegadas: HashSet<Seccion>,
    cerradas: HashMap<Grupo, HashSet<String>>,
    mensaje: Entity<Editor>,
    borradores: HashMap<String, String>, // por raíz: uno solo se colaba en el commit de otro repo
    filtro: Entity<Campo>,
    trabajando: bool,
    lineas: Vec<Linea>,
    lista: ListState,
    lee_historia: Option<Task<()>>,
    lee_detalle: Option<Task<()>>,
    guarda: Option<Task<()>>,
}
impl EventEmitter<Pedir> for Cambios {}
impl EventEmitter<Releer> for Cambios {}

fn avisar(texto: String) -> Pedir {
    Pedir::new(move |v, _, cx| v.avisar(texto.clone(), cx))
}

fn contar(texto: &'static str) -> Pedir {
    Pedir::new(move |v, _, cx| v.contar(texto, cx))
}

impl Cambios {
    pub fn new(serv: Servidor, borradores: HashMap<String, String>, cx: &mut Context<Self>) -> Self {
        cx.observe_global::<Tema>(|c, _| c.lista.remeasure()).detach(); // con otro zoom cambian los altos
        let mensaje = cx.new(|cx| Editor::new(tr!("Mensaje del commit"), cx).de_renglones(Some(med(160.))));
        cx.subscribe(&mensaje, |c: &mut Self, m, e: &editor::Suceso, cx| {
            if let (editor::Suceso::Cambio, Some(r)) = (e, &c.repo) {
                match m.read(cx).texto() {
                    "" => drop(c.borradores.remove(&r.root)),
                    t => drop(c.borradores.insert(r.root.clone(), t.to_string())),
                }
                c.guardar_borradores(cx);
                cx.notify();
            }
        })
        .detach();
        let filtro = cx.new(|cx| Campo::new(tr!("Filtrar por asunto, hash, autor o rama…"), cx));
        cx.subscribe(&filtro, |c: &mut Self, _, _: &Cambio, cx| c.armar(cx)).detach();
        Self {
            serv,
            sesion: String::new(),
            cwd: String::new(),
            repo: None,
            historia: None,
            abierto: None,
            detalle: None,
            plegadas: HashSet::from([Seccion::Sincro]),
            cerradas: HashMap::new(),
            mensaje,
            borradores,
            filtro,
            trabajando: false,
            lineas: vec![],
            lista: ListState::new(0, ListAlignment::Top, px(300.)),
            lee_historia: None,
            lee_detalle: None,
            guarda: None,
        }
    }

    pub fn borradores(&self) -> HashMap<String, String> {
        self.borradores.clone()
    }

    fn guardar_borradores(&mut self, cx: &mut Context<Self>) {
        self.guarda = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(600)).await;
            this.update(cx, |_, cx| cx.emit(Pedir::new(|v, _, cx| v.guardar_borradores(cx))))
                .ok();
        }));
    }

    pub fn poner(&mut self, sesion: &str, cwd: &str, cx: &mut Context<Self>) {
        if self.sesion == sesion && self.cwd == cwd {
            return;
        }
        (self.sesion, self.cwd) = (sesion.into(), cwd.into());
        (self.repo, self.historia, self.lee_historia) = (None, None, None);
        (self.abierto, self.detalle, self.lee_detalle) = (None, None, None);
        self.armar(cx);
    }

    pub fn poner_repo(&mut self, r: Rc<Repo>, cx: &mut Context<Self>) {
        if self.repo.as_ref() == Some(&r) {
            return;
        }
        let otra = self.repo.as_ref().is_none_or(|x| x.root != r.root);
        self.repo = Some(r.clone());
        if otra {
            let borrador = self.borradores.get(&r.root).cloned().unwrap_or_default();
            if self.mensaje.read(cx).texto() != borrador {
                self.mensaje.update(cx, |m, cx| m.cargar(borrador, cx));
            }
        }
        if r.repo {
            self.leer_historia(cx);
        }
        self.armar(cx);
    }

    fn ruta(&self, resto: &str) -> String {
        format!("/api/sessions/{}/git{resto}", self.sesion)
    }

    fn leer_historia(&mut self, cx: &mut Context<Self>) {
        let (s, a, b) = (self.serv.clone(), self.ruta("/graph?limit=300"), self.ruta("/inout"));
        let t = cx.background_executor().spawn(async move {
            // Un repo sin commits o sin remoto falla en uno de los dos: no es motivo para no mostrar el resto.
            let grafo: Grafo = s.leer(&a).unwrap_or_default();
            let carriles = git::carriles(&grafo.commits);
            Historia {
                ancho: git::ancho(&carriles).min(CARRILES),
                carriles,
                grafo,
                pendientes: s.leer(&b).unwrap_or_default(),
            }
        });
        self.lee_historia = Some(cx.spawn(async move |this, cx| {
            let h = t.await;
            this.update(cx, |c, cx| {
                c.historia = Some(h);
                c.armar(cx);
            })
            .ok();
        }));
    }

    /// Rehace la lista tocando solo lo que cambió: así no se corre lo que se está mirando.
    fn armar(&mut self, cx: &mut Context<Self>) {
        let nueva = self.contar_lineas(self.filtro.read(cx).texto());
        let (r, n) = diferencia(&self.lineas, &nueva);
        if !r.is_empty() || n > 0 {
            self.lista.splice(r, n);
        }
        self.lineas = nueva;
        cx.notify();
    }

    fn contar_lineas(&self, filtro: &str) -> Vec<Linea> {
        let mut v = vec![];
        let Some(r) = self.repo.as_ref().filter(|r| r.repo) else { return v };
        let abierta = |s| !self.plegadas.contains(&s);
        if r.files.is_empty() {
            v.push(Linea::Nada(tr!("No hay cambios para commitear.")));
        }
        let vacias = HashSet::new();
        for g in Grupo::TODOS {
            let suyos: Vec<(usize, &str)> = r
                .files
                .iter()
                .enumerate()
                .filter(|(_, a)| g.tiene(a))
                .map(|(i, a)| (i, a.path.as_str()))
                .collect();
            if suyos.is_empty() {
                continue;
            }
            let s = Seccion::De(g);
            v.push(Linea::Titulo(s, suyos.len(), abierta(s)));
            if abierta(s) {
                let ramas = git::arbol(suyos.into_iter(), self.cerradas.get(&g).unwrap_or(&vacias));
                v.extend(ramas.into_iter().map(|x| Linea::Rama(g, x)));
            }
        }
        let Some(h) = &self.historia else { return v };
        let p = &h.pendientes;
        if p.upstream {
            v.push(Linea::Titulo(
                Seccion::Sincro,
                p.incoming.len() + p.outgoing.len(),
                abierta(Seccion::Sincro),
            ));
            if abierta(Seccion::Sincro) {
                for (entra, titulo, suyos) in [(true, tr!("Para bajar"), &p.incoming), (false, tr!("Para subir"), &p.outgoing)] {
                    if !suyos.is_empty() {
                        v.push(Linea::Sentido(titulo, suyos.len()));
                        v.extend((0..suyos.len()).map(|i| Linea::Suelto(entra, i)));
                    }
                }
                if p.incoming.is_empty() && p.outgoing.is_empty() {
                    v.push(Linea::Nada(tr!("Nada para bajar ni subir, según el último fetch.")));
                }
            }
        }
        let commits = &h.grafo.commits;
        v.push(Linea::Titulo(Seccion::Grafo, commits.len(), abierta(Seccion::Grafo)));
        if !abierta(Seccion::Grafo) {
            return v;
        }
        if commits.is_empty() {
            v.push(Linea::Nada(tr!("Todavía no hay commits.")));
            return v;
        }
        v.push(Linea::Filtro);
        let antes = v.len();
        for (i, c) in commits.iter().enumerate().filter(|(_, c)| git::coincide(c, filtro)) {
            v.push(Linea::Commit(i));
            if self.abierto.as_ref() == Some(&c.hash) {
                v.push(Linea::Detalle(i, self.detalle.is_some()));
                v.extend((0..self.detalle.as_ref().map_or(0, |d| d.files.len())).map(Linea::Tocado));
            }
        }
        if v.len() == antes {
            v.push(Linea::Nada(tr!("Ningún commit coincide.")));
        }
        v
    }

    // ---------------------------------------------------------------- acciones

    /// Le pide algo a git y vuelve a leer el repo, salga bien o mal.
    fn hacer(&mut self, que: &str, cuerpo: Value, bien: Option<&'static str>, cx: &mut Context<Self>) {
        let (s, ruta) = (self.serv.clone(), self.ruta(que));
        let t = cx.background_executor().spawn(async move { s.enviar("POST", &ruta, cuerpo) });
        cx.spawn(async move |this, cx| {
            let r = t.await;
            this.update(cx, |_, cx| {
                match (r, bien) {
                    (Err(e), _) => cx.emit(avisar(trf!("Git no pudo: {e:#}", "Git couldn't do it: {e:#}"))),
                    (_, Some(b)) => cx.emit(contar(b)),
                    _ => {}
                }
                cx.emit(Releer);
            })
            .ok();
        })
        .detach();
    }

    fn mover(&mut self, g: Grupo, rutas: Vec<String>, cx: &mut Context<Self>) {
        let que = if g == Grupo::Stage { "/unstage" } else { "/stage" };
        self.hacer(que, json!({ "paths": rutas }), None, cx);
    }

    fn mover_todo(&mut self, g: Grupo, cx: &mut Context<Self>) {
        if g == Grupo::Stage {
            return self.hacer("/unstage", json!({"all": true}), None, cx);
        }
        let Some(r) = &self.repo else { return };
        let rutas = r.files.iter().filter(|a| g.tiene(a)).flat_map(|a| git::rutas(a, g)).collect();
        self.mover(g, rutas, cx);
    }

    fn cuantos(&self, g: Grupo) -> usize {
        self.repo.as_ref().map_or(0, |r| r.files.iter().filter(|a| g.tiene(a)).count())
    }

    fn commitear(&mut self, cx: &mut Context<Self>) {
        let vacio = self.mensaje.read(cx).texto().trim().is_empty();
        let hay = self.repo.as_ref().is_some_and(|r| !r.files.is_empty());
        if self.trabajando || vacio {
            return;
        }
        if self.cuantos(Grupo::Conflictos) > 0 {
            return cx.emit(contar(tr!("Resolvé los conflictos antes de hacer el commit")));
        }
        if self.cuantos(Grupo::Stage) > 0 {
            return self.confirmar(false, cx);
        }
        if !hay {
            return cx.emit(contar(tr!("No hay cambios para commitear")));
        }
        let (este, sesion) = (cx.entity(), self.sesion.clone());
        cx.emit(Pedir::new(move |v, window, cx| {
            let d = cx.new(|cx| {
                let texto = tr!("No hay nada en stage: van todos los cambios, también los archivos sin seguimiento.");
                Dialogo::confirmar(tr!("¿Agregar todo y hacer el commit?"), texto, tr!("Commitear todo"), cx).tranquilo()
            });
            let (este, sesion) = (este.clone(), sesion.clone());
            let si = move |cx: &mut Context<crate::ventana::Ventana>| {
                este.update(cx, |c, cx| {
                    // Mientras se preguntaba se pudo pasar a otra sesión: el sí era para esta.
                    if c.sesion == sesion {
                        c.confirmar(true, cx)
                    }
                })
            };
            v.preguntar(d, Box::new(move |_, _, _, _, cx| si(cx)), window, cx);
        }));
    }

    fn confirmar(&mut self, todo: bool, cx: &mut Context<Self>) {
        let Some(raiz) = self.repo.as_ref().map(|r| r.root.clone()) else {
            return;
        };
        let (s, ruta) = (self.serv.clone(), self.ruta("/commit"));
        let escrito = self.mensaje.read(cx).texto().to_string();
        let cuerpo = json!({"message": escrito.trim(), "stageAll": todo});
        self.trabajando = true;
        cx.notify();
        let t = cx.background_executor().spawn(async move { s.enviar("POST", &ruta, cuerpo) });
        cx.spawn(async move |this, cx| {
            let r = t.await;
            this.update(cx, |c, cx| {
                c.trabajando = false;
                match r {
                    // El borrador queda: si un hook lo rechazó, se corrige y se vuelve a probar.
                    Err(e) => cx.emit(avisar(trf!("No se hizo el commit: {e:#}", "The commit wasn't made: {e:#}"))),
                    Ok(()) => {
                        // Solo se borra lo que se mandó: mientras corrían los hooks se pudo escribir otra cosa.
                        if c.borradores.get(&raiz) == Some(&escrito) {
                            c.borradores.remove(&raiz);
                            c.guardar_borradores(cx);
                            if c.repo.as_ref().is_some_and(|r| r.root == raiz) {
                                c.mensaje.update(cx, |m, cx| m.cargar(String::new(), cx));
                            }
                        }
                        cx.emit(contar(tr!("Commit hecho. Para subirlo, hacé push en la terminal.")));
                    }
                }
                cx.emit(Releer);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn desplegar(&mut self, hash: String, cx: &mut Context<Self>) {
        (self.detalle, self.lee_detalle) = (None, None);
        if self.abierto.as_ref() == Some(&hash) {
            self.abierto = None;
            return self.armar(cx);
        }
        let (s, ruta) = (self.serv.clone(), self.ruta(&format!("/commit?hash={hash}")));
        self.abierto = Some(hash);
        let t = cx.background_executor().spawn(async move { s.leer::<Detalle>(&ruta) });
        self.lee_detalle = Some(cx.spawn(async move |this, cx| {
            let r = t.await;
            this.update(cx, |c, cx| {
                c.detalle = Some(r.unwrap_or_else(|e| Detalle {
                    message: trf!("No se pudo leer: {e:#}", "Couldn't read it: {e:#}"),
                    ..Default::default()
                }));
                c.armar(cx);
            })
            .ok();
        }));
        self.armar(cx);
    }

    fn diff(&self, ruta: &str, modo: &'static str, hash: &str) -> Fuente {
        Fuente::Diff {
            sesion: self.sesion.clone(),
            raiz: self.repo.as_ref().map(|r| r.root.clone()).unwrap_or_default(),
            ruta: ruta.into(),
            modo,
            hash: hash.into(),
        }
    }

    fn menu(&self, titulo: String, items: Vec<Item>, donde: gpui::Point<gpui::Pixels>, cx: &mut Context<Self>) {
        cx.emit(Pedir::new(move |v, window, cx| {
            v.abrir_menu(titulo.clone(), items.clone(), donde, window, cx)
        }));
    }

    fn menu_cambio(&self, a: &Archivo, g: Grupo, e: &MouseDownEvent, cx: &mut Context<Self>) {
        let f = self.diff(&a.path, g.modo(), "");
        let (f1, f2, este, rutas) = (f.clone(), f.clone(), cx.entity(), git::rutas(a, g));
        let r = Resuelta {
            path: f.ruta().unwrap_or_default(),
            exists: g.letra(a) != "D",
            ..Default::default()
        };
        let mover = Item::new(
            if g == Grupo::Stage {
                tr!("Sacar de stage")
            } else {
                tr!("Agregar a stage")
            },
            move |_, _, cx| este.update(cx, |c, cx| c.mover(g, rutas.clone(), cx)),
        );
        let (sesion, suya, donde, titulo) = (self.sesion.clone(), a.path.clone(), e.position, a.path.clone());
        let propios = vec![
            Item::new(tr!("Ver el diff"), move |v, window, cx| v.ver(f1.clone(), true, window, cx)).icono("ojo"),
            Item::new(tr!("Ver el diff en el panel derecho"), move |v, window, cx| {
                v.ver(f2.clone(), false, window, cx)
            })
            .icono("lateral"),
            mover.icono(if g == Grupo::Stage { "menos" } else { "mas" }),
        ];
        cx.emit(Pedir::new(move |v, window, cx| {
            let mut items = propios.clone();
            let mut del_disco = v.items_archivo(&sesion, &r, 0);
            del_disco[0] = del_disco[0].clone().raya();
            items.extend(del_disco);
            let suya = suya.clone();
            items.push(Item::new(tr!("Copiar la ruta en el repo"), move |v, _, cx| v.copiar(&suya, cx)).icono("copiar"));
            v.abrir_menu(titulo.clone(), items, donde, window, cx);
        }));
    }

    fn menu_commit(&self, c: &Commit, e: &MouseDownEvent, cx: &mut Context<Self>) {
        let f = Fuente::Commit {
            sesion: self.sesion.clone(),
            hash: c.hash.clone(),
            asunto: c.subject.clone(),
        };
        let (f1, hash, asunto) = (f.clone(), c.hash.clone(), c.subject.clone());
        let items = vec![
            Item::new(tr!("Ver el commit completo"), move |v, window, cx| {
                v.ver(f.clone(), true, window, cx)
            })
            .icono("ojo"),
            Item::new(tr!("Ver el commit en el panel derecho"), move |v, window, cx| {
                v.ver(f1.clone(), false, window, cx)
            })
            .icono("lateral"),
            Item::new(tr!("Copiar el hash"), move |v, _, cx| v.copiar(&hash, cx))
                .icono("copiar")
                .raya(),
            Item::new(tr!("Copiar el asunto"), move |v, _, cx| v.copiar(&asunto, cx)).icono("copiar"),
        ];
        self.menu(c.subject.clone(), items, e.position, cx);
    }
}
