//! Las tarjetas de una cuenta de Jira: filtros, lista por estado y el detalle al lado. Hay una sola pantalla y se le dice qué cuenta mostrar.
//! El dibujo está en `panel/vista.rs`.
//! No consulta sola lo que se ve; lo que sí lleva al día es el número de cada cuenta y las novedades, que ya las junta el servidor.
mod vista;

use std::{collections::HashMap, path::PathBuf, time::Duration};

use gpui::{App, AppContext, Context, Entity, EventEmitter, FocusHandle, KeyDownEvent, ScrollHandle, Task, Window};
use serde::Deserialize;

use super::{Costumbre, Cuenta, Detalle, Novedad, Propio, Tarjeta, Tarjetas, Vinculada, Vista, cuadros::Sprints, por_estado};
use crate::{
    api::{Servidor, nulo},
    campo::{Cambio, Campo},
    derecho::Pedir,
    fecha,
    tabla::{Columna, Grupo, Tabla},
    tema::Tema,
    ventana::Ventana,
    visor::{self, Fuente, Visor},
};

const FRESCA: i64 = 15 * 60; // segundos que una lista se usa tal cual
const DETALLE_FRESCO: i64 = 2 * 60;
const CONTEO_FRESCO: i64 = 5 * 60;
const MAX_NOVEDADES: usize = 12;
const TOPE: usize = 100; // tarjetas que trae el servidor de una vez
const MAX_CLAVES: usize = 100; // las que acepta el servidor de una vez

const FILTROS: [(&str, &str); 5] = [
    ("assigned", "Asignado"),
    ("reported", "Reportado"),
    ("all", "Todo abierto"),
    ("done", "Hecho"),
    ("keys", "Con sesión"),
];
const COLUMNAS: [Columna; 4] = [
    Columna {
        id: "prioridad",
        titulo: "Prioridad",
        ancho: 96.,
    },
    Columna {
        id: "asignado",
        titulo: "Asignado",
        ancho: 150.,
    },
    Columna {
        id: "actualizado",
        titulo: "Actualizado",
        ancho: 96.,
    },
    // Ya lo dice el grupo: es la primera que se va si falta lugar.
    Columna {
        id: "estado",
        titulo: "Estado",
        ancho: 140.,
    },
];

/// Qué se sabe de lo que tiene sin terminar una cuenta.
#[derive(Clone, PartialEq, Debug)]
pub enum Conteo {
    Sin,
    Activas(usize),
    Falla(String),
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Novedades {
    #[serde(deserialize_with = "nulo")]
    events: Vec<Novedad>,
}

pub(super) struct Abierta {
    pub(super) tarjeta: Tarjeta,
    visor: Option<Entity<Visor>>,
    error: String,
}

pub struct Panel {
    pub(super) serv: Servidor,
    pub buscador: Entity<Campo>,
    pub ancho: f32, // lo pone la ventana antes de dibujar
    pub costumbres: HashMap<String, Costumbre>,
    pub cuentas: Vec<Cuenta>,
    pub cual: String,
    pub(super) datos: Tarjetas,
    guardadas: HashMap<String, Tarjetas>, // por cuenta y filtro, como estaban la última vez
    conteos: HashMap<String, Conteo>,
    contado: i64,
    novedades: Option<Vec<Novedad>>, // nada: todavía no se leyeron
    vinculadas: Vec<(String, Vinculada)>,
    pub(super) tabla: Tabla,
    pub(super) abierta: Option<Abierta>,
    vistas: HashMap<String, (i64, Tarjeta, Entity<Visor>)>,
    propios: Vec<Propio>,
    recien: HashMap<String, Tarjeta>, // cambiadas desde acá, por cuenta y clave: la búsqueda de Jira tarda en enterarse
    pub(super) sprints: Sprints,
    pub(super) rollo_tablero: ScrollHandle,
    pub(super) rollos: HashMap<String, ScrollHandle>, // de cada columna del tablero
    foco: FocusHandle,
    carga: Option<Task<()>>,
    carga_detalle: Option<Task<()>>,
    sondeo: Option<Task<()>>,
    otra_vez: bool, // llegó otro aviso mientras se preguntaba
}
impl EventEmitter<Pedir> for Panel {}

fn guardada() -> Option<PathBuf> {
    crate::ventana::archivo_propio("jira")
}

impl Panel {
    pub fn new(serv: Servidor, costumbres: HashMap<String, Costumbre>, cx: &mut Context<Self>) -> Self {
        cx.observe_global::<Tema>(|v, _| v.tabla.estado.remeasure()).detach(); // con otro zoom cambian los altos
        let buscador = cx.new(|cx| Campo::new(tr!("Buscar texto, clave o número"), cx));
        cx.subscribe(&buscador, |p: &mut Self, _, _: &Cambio, cx| p.cargar(false, cx))
            .detach();
        let guardadas = guardada().and_then(|p| std::fs::read(p).ok());
        let mut p = Self {
            serv,
            buscador,
            ancho: 0.,
            costumbres,
            cuentas: vec![],
            cual: String::new(),
            datos: Tarjetas::default(),
            guardadas: guardadas.and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default(),
            conteos: HashMap::new(),
            contado: 0,
            novedades: None,
            vinculadas: vec![],
            tabla: Tabla::new(),
            abierta: None,
            vistas: HashMap::new(),
            propios: vec![],
            recien: HashMap::new(),
            sprints: Sprints::default(),
            rollo_tablero: ScrollHandle::new(),
            rollos: HashMap::new(),
            foco: cx.focus_handle(),
            carga: None,
            carga_detalle: None,
            sondeo: None,
            otra_vez: false,
        };
        p.sondear(Duration::ZERO, cx);
        p
    }

    // ---------------------------------------------------------------- lo que se lleva al día

    /// Algo cambió en el servidor. Claude trabajando avisa sin parar: se junta y se pregunta una vez.
    pub fn pulso(&mut self, cx: &mut Context<Self>) {
        if self.sondeo.as_ref().is_none_or(|s| s.is_ready()) {
            self.sondear(Duration::from_millis(1500), cx);
        } else {
            self.otra_vez = true;
        }
    }

    fn sondear(&mut self, espera: Duration, cx: &mut Context<Self>) {
        self.otra_vez = false;
        let s = self.serv.clone();
        self.sondeo = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(espera).await;
            let serv = s.clone();
            let t = cx.background_executor().spawn(async move {
                let cuentas = serv.leer::<Option<Vec<Cuenta>>>("/api/jira/accounts")?.unwrap_or_default();
                anyhow::Ok((cuentas, serv.leer::<Novedades>("/api/jira/events")?.events))
            });
            // Si el servidor no contesta ya lo dice la ventana; acá se vuelve a preguntar con el próximo aviso.
            if let Ok((cuentas, novedades)) = t.await {
                let contar = this.update(cx, |p, cx| p.al_dia(cuentas, novedades, cx)).unwrap_or_default();
                // Contar puede tardar: el servidor guarda la respuesta unos minutos y después vuelve a Jira. Cada cuenta se muestra
                // al llegar, así una caída no frena a las demás.
                for id in contar {
                    let (serv, ruta) = (s.clone(), format!("/api/jira/accounts/{id}/issues"));
                    let t = cx.background_executor().spawn(async move { serv.leer::<Tarjetas>(&ruta) });
                    let n = match t.await {
                        Ok(t) if t.error.is_empty() => Conteo::Activas(t.issues.iter().filter(|x| x.category != "done").count()),
                        Ok(t) => Conteo::Falla(t.error),
                        Err(e) => Conteo::Falla(format!("{e:#}")),
                    };
                    let puesto = this.update(cx, |p, cx| {
                        p.conteos.insert(id, n);
                        cx.notify();
                    });
                    if puesto.is_err() {
                        return;
                    }
                }
            }
            this.update(cx, |p, cx| {
                p.sondeo = None;
                if p.otra_vez {
                    p.sondear(Duration::from_millis(1500), cx);
                }
            })
            .ok();
        }));
    }

    /// Devuelve las cuentas que hay que volver a contar.
    fn al_dia(&mut self, cuentas: Vec<Cuenta>, novedades: Vec<Novedad>, cx: &mut Context<Self>) -> Vec<String> {
        let nuevas: Vec<Novedad> = match &self.novedades {
            None => vec![], // la primera lectura no avisa: es lo que ya había
            Some(antes) => novedades.iter().filter(|n| !antes.iter().any(|a| a.id == n.id)).cloned().collect(),
        };
        let contar = self.novedades.is_none()
            || !nuevas.is_empty()
            || cuentas.iter().any(|c| !self.conteos.contains_key(&c.id))
            || fecha::ahora() - self.contado > CONTEO_FRESCO;
        let primera = self.novedades.is_none();
        self.novedades = Some(novedades);
        self.cuentas = cuentas;
        if primera || !nuevas.is_empty() {
            self.vistas.clear();
            // Lo que se está mirando también cambió; si no cambió, sale de lo guardado y no se consulta nada.
            if self.carga.is_some() {
                self.cargar(false, cx);
            }
        }
        self.propios.retain(|p| fecha::ahora() - p.cuando < Propio::DURA);
        let (sabidas, nuevas): (Vec<Novedad>, Vec<Novedad>) = nuevas
            .into_iter()
            .filter(|n| !n.seen)
            .partition(|n| self.propios.iter().any(|p| p.explica(n)));
        self.vistas(sabidas.into_iter().map(|n| n.id).collect(), cx);
        if !nuevas.is_empty() {
            Self::pedir(cx, move |v, _, cx| v.contar_novedades(&nuevas, cx));
        }
        cx.notify();
        if !contar {
            return vec![];
        }
        self.contado = fecha::ahora();
        self.cuentas.iter().map(|c| c.id.clone()).collect()
    }

    /// Qué sesión trabaja con cada tarjeta, para decirlo en la lista.
    pub fn poner_vinculadas(&mut self, v: Vec<(String, Vinculada)>, cx: &mut Context<Self>) {
        if self.vinculadas != v {
            self.vinculadas = v;
            if self.costumbre().filtro == "keys" && self.carga.is_some() {
                self.cargar(false, cx);
            }
            cx.notify();
        }
    }

    pub fn sesiones(&self, cuenta: &str, clave: &str) -> Vec<Vinculada> {
        let suyas = self.vinculadas.iter().filter(|(c, v)| c == cuenta && v.clave == clave);
        suyas.map(|(_, v)| v.clone()).collect()
    }

    fn claves(&self) -> Vec<&str> {
        let mut v: Vec<&str> = self
            .vinculadas
            .iter()
            .filter(|(c, _)| *c == self.cual)
            .map(|(_, v)| v.clave.as_str())
            .collect();
        v.sort_unstable();
        v.dedup();
        v
    }

    pub fn conteo(&self, cuenta: &str) -> Conteo {
        self.conteos.get(cuenta).cloned().unwrap_or(Conteo::Sin)
    }

    pub fn sin_ver(&self, cuenta: &str) -> usize {
        self.de_la_cuenta(cuenta).filter(|n| !n.seen).count()
    }

    fn de_la_cuenta<'a>(&'a self, cuenta: &'a str) -> impl Iterator<Item = &'a Novedad> {
        self.novedades.iter().flatten().filter(move |n| n.account == cuenta)
    }

    /// Las da por vistas: acá, en el celular y en las otras ventanas.
    pub fn vistas(&mut self, ids: Vec<String>, cx: &mut Context<Self>) {
        if ids.is_empty() {
            return;
        }
        for n in self.novedades.iter_mut().flatten().filter(|n| ids.contains(&n.id)) {
            n.seen = true;
        }
        Self::pedir(cx, move |v, _, cx| {
            v.pedir("POST", "/api/jira/events/seen".into(), serde_json::json!({"ids": ids}), cx)
        });
        cx.notify();
    }

    // ---------------------------------------------------------------- qué se ve

    fn cuenta(&self) -> Option<&Cuenta> {
        self.cuentas.iter().find(|c| c.id == self.cual)
    }

    pub(super) fn costumbre(&self) -> Costumbre {
        self.costumbres.get(&self.cual).cloned().unwrap_or_default()
    }

    /// Quién recibe lo que se escribe.
    pub fn foco(&self, cx: &App) -> FocusHandle {
        match &self.abierta {
            Some(Abierta { visor: Some(x), .. }) => x.read(cx).foco.clone(),
            Some(_) => self.foco.clone(),
            None if self.costumbre().vista == Vista::Sprint => self.foco.clone(), // ahí no hay buscador
            None => self.buscador.read(cx).foco.clone(),
        }
    }

    pub fn mostrar(&mut self, cuenta: &str, cx: &mut Context<Self>) {
        if self.cual != cuenta {
            self.cual = cuenta.into();
            self.abierta = None;
            self.carga_detalle = None;
            self.buscador.update(cx, |b, cx| b.poner(String::new(), cx));
            self.empezar(cx);
        } else {
            self.leer(false, cx);
        }
    }

    /// Trae lo que muestra la vista elegida.
    fn leer(&mut self, de_nuevo: bool, cx: &mut Context<Self>) {
        match self.costumbre().vista {
            Vista::Sprint => self.cargar_sprint(de_nuevo, cx),
            _ => self.cargar(de_nuevo, cx),
        }
    }

    fn ver_como(&mut self, vista: Vista, window: &mut Window, cx: &mut Context<Self>) {
        if self.costumbre().vista != vista {
            self.acomodar(|c| c.vista = vista, cx);
            self.leer(false, cx);
            window.focus(&self.foco(cx), cx);
        }
    }

    /// Otra cuenta u otro filtro: lo que había no es de esto.
    fn empezar(&mut self, cx: &mut Context<Self>) {
        self.datos = Tarjetas::default();
        self.tabla.marcada = None;
        self.armar(false, cx);
        self.leer(false, cx);
    }

    pub fn cargar(&mut self, de_nuevo: bool, cx: &mut Context<Self>) {
        let c = self.costumbre();
        let texto = self.buscador.read(cx).texto().trim().to_string();
        let con_sesion = c.filtro == "keys";
        // Lo buscado y lo que depende de las sesiones cambia todo el tiempo: no se guarda.
        let clave = (texto.is_empty() && !con_sesion).then(|| format!("{}|{}|{}", self.cual, c.filtro, c.sprint));
        if let Some(g) = clave.as_ref().and_then(|k| self.guardadas.get(k)).cloned() {
            // Una novedad posterior a la lista la contradice, sea del filtro que sea.
            let vieja = self.de_la_cuenta(&self.cual).any(|n| n.at > g.fetched_at);
            let fresca = !vieja && fecha::ahora() - g.fetched_at / 1000 < FRESCA;
            self.poner(g, cx);
            if fresca && !de_nuevo {
                self.carga = Some(Task::ready(()));
                return;
            }
        }
        let espera = Duration::from_millis(if texto.is_empty() { 0 } else { 350 });
        let mut q = vec![("preset", c.filtro.clone())];
        if !texto.is_empty() {
            q.push(("q", texto));
        }
        if con_sesion {
            let claves: Vec<&str> = self.claves().into_iter().take(MAX_CLAVES).collect();
            q.push(("keys", claves.join(",")));
        } else if c.sprint {
            q.push(("sprint", "1".into()));
        }
        let (s, ruta) = (self.serv.clone(), format!("/api/jira/accounts/{}/search", self.cual));
        let reloj = cx.background_executor().clone();
        let t = cx.background_executor().spawn(async move {
            reloj.timer(espera).await;
            let q: Vec<(&str, &str)> = q.iter().map(|(k, v)| (*k, v.as_str())).collect();
            s.leer_con::<Tarjetas>(&ruta, &q).unwrap_or_else(|e| Tarjetas {
                error: format!("{e:#}"),
                ..Default::default()
            })
        });
        // Guardar la tarea nueva corta la anterior: una respuesta vieja no pisa a la que se pidió después.
        self.carga = Some(cx.spawn(async move |this, cx| {
            let d = t.await;
            this.update(cx, |p, cx| {
                p.carga = Some(Task::ready(()));
                let d = p.corregir(d);
                if d.error.is_empty()
                    && let Some(k) = clave
                {
                    p.guardar(k, d.clone(), cx);
                }
                p.poner(d, cx);
            })
            .ok();
        }));
        cx.notify();
    }

    fn cargando(&self) -> bool {
        self.carga.as_ref().is_some_and(|c| !c.is_ready())
    }

    fn guardar(&mut self, clave: String, d: Tarjetas, cx: &mut Context<Self>) {
        self.guardadas.insert(clave, d);
        let hay = &self.cuentas;
        if !hay.is_empty() {
            self.guardadas.retain(|k, _| hay.iter().any(|c| k.split('|').next() == Some(&c.id)));
        }
        self.escribir(cx);
    }

    fn escribir(&self, cx: &Context<Self>) {
        let bytes = serde_json::to_vec(&self.guardadas).unwrap_or_default();
        cx.background_executor()
            .spawn(async move {
                if let Some(p) = guardada() {
                    p.parent().map(std::fs::create_dir_all);
                    std::fs::write(p, bytes).ok();
                }
            })
            .detach();
    }

    /// Pone lo que se sabe de las recién cambiadas donde la búsqueda todavía trae lo de antes.
    fn corregir(&mut self, mut d: Tarjetas) -> Tarjetas {
        for x in &mut d.issues {
            let k = format!("{}|{}", self.cual, x.key);
            if let Some(r) = self.recien.get(&k) {
                if r.updated > x.updated {
                    *x = r.clone();
                } else {
                    self.recien.remove(&k); // ya se enteró
                }
            }
        }
        d
    }

    /// Se cambió una tarjeta en Jira desde esta ventana: lo guardado de esa cuenta ya no vale.
    pub fn cambiada(&mut self, cuenta: &str, clave: &str, quedo: &str, window: &mut Window, cx: &mut Context<Self>) {
        let k = format!("{cuenta}|{clave}");
        self.propios.push(Propio {
            cuenta: cuenta.into(),
            clave: clave.into(),
            quedo: quedo.into(),
            cuando: fecha::ahora(),
        });
        self.vistas.remove(&k);
        self.guardadas.retain(|g, _| g.split('|').next() != Some(cuenta));
        self.escribir(cx);
        self.contado = 0;
        self.pulso(cx);
        let (s, cuenta, clave) = (self.serv.clone(), cuenta.to_string(), clave.to_string());
        let ruta = format!("/api/jira/accounts/{cuenta}/issues/{clave}");
        let t = cx.background_executor().spawn(async move { s.leer::<Detalle>(&ruta) });
        cx.spawn_in(window, async move |this, cx| {
            let r = t.await;
            this.update_in(cx, |p, window, cx| {
                let suya = p.cual == cuenta;
                if let Ok(d) = r {
                    p.recien.insert(k.clone(), d.tarjeta.clone());
                    if suya {
                        let d2 = std::mem::take(&mut p.datos);
                        p.datos = p.corregir(d2);
                        p.armar(true, cx);
                        if p.abierta.as_ref().is_some_and(|a| a.tarjeta.key == clave) {
                            p.poner_detalle(k, d, window, cx);
                        }
                    }
                }
                // Si nunca se miró esta cuenta no hay nada que volver a pedir.
                if suya && p.carga.is_some() {
                    p.cargar(true, cx);
                }
                if suya && p.costumbre().vista == Vista::Sprint {
                    p.cargar_sprint(true, cx);
                }
            })
            .ok();
        })
        .detach();
    }

    fn poner(&mut self, d: Tarjetas, cx: &mut Context<Self>) {
        if d.error.is_empty() {
            let marcada = self.tabla.marcada.and_then(|i| self.datos.issues.get(i)).map(|x| x.key.clone());
            self.datos = d;
            self.tabla.marcada = marcada.and_then(|k| self.datos.issues.iter().position(|x| x.key == k));
        } else {
            self.datos.error = d.error; // lo de antes se sigue viendo, con el aviso
        }
        self.armar(true, cx);
    }

    fn armar(&mut self, misma: bool, cx: &mut Context<Self>) {
        let orden = self.costumbre().orden;
        let t = cx.global::<Tema>();
        let grupos = por_estado(&self.datos.issues, &orden)
            .into_iter()
            .map(|(x, v)| {
                let g = Grupo {
                    clave: x.status.clone(),
                    titulo: x.status.clone().into(),
                    cuantas: v.len(),
                    color: Some(x.tinta(t)),
                };
                (g, v)
            })
            .collect();
        self.tabla.armar(grupos, misma);
        self.poner_rollos();
        cx.notify();
    }

    pub(super) fn pedir(cx: &mut Context<Self>, hace: impl Fn(&mut Ventana, &mut Window, &mut Context<Ventana>) + 'static) {
        cx.emit(Pedir::new(hace));
    }

    pub(super) fn acomodar(&mut self, cambio: impl FnOnce(&mut Costumbre), cx: &mut Context<Self>) {
        cambio(self.costumbres.entry(self.cual.clone()).or_default());
        Self::pedir(cx, |v, _, cx| v.guardar_jira(cx));
        cx.notify();
    }

    fn filtrar(&mut self, filtro: &str, cx: &mut Context<Self>) {
        if self.costumbre().filtro != filtro {
            self.acomodar(|c| c.filtro = filtro.into(), cx);
            self.empezar(cx);
        }
    }

    /// Corre un estado un lugar.
    fn correr(&mut self, estado: &str, abajo: bool, cx: &mut Context<Self>) {
        let Some(i) = self.tabla.grupos.iter().position(|g| g.clave == estado) else {
            return;
        };
        let j = if abajo { i + 1 } else { i.wrapping_sub(1) };
        if let Some(otro) = self.tabla.grupos.get(j).map(|g| g.clave.clone()) {
            self.llevar(estado, &otro, cx);
        }
    }

    /// Pone un estado en el lugar de otro. Se recuerda el orden de lo que hay a la vista, y detrás los que este filtro no muestra.
    pub(super) fn llevar(&mut self, estado: &str, adonde: &str, cx: &mut Context<Self>) {
        let mut v: Vec<String> = self.tabla.grupos.iter().map(|g| g.clave.clone()).collect();
        let lugar = |e: &str| v.iter().position(|x| x == e);
        if let (Some(i), Some(j)) = (lugar(estado), lugar(adonde))
            && i != j
        {
            let este = v.remove(i);
            v.insert(j, este);
            let otros = self.costumbre().orden.into_iter().filter(|e| !v.contains(e)).collect::<Vec<_>>();
            v.extend(otros);
            self.acomodar(|c| c.orden = v, cx);
            self.armar(true, cx);
        }
    }

    pub fn abrir(&mut self, x: Tarjeta, window: &mut Window, cx: &mut Context<Self>) {
        self.tabla.marcada = self.datos.issues.iter().position(|y| y.key == x.key);
        let (clave, k) = (x.key.clone(), format!("{}|{}", self.cual, x.key));
        self.carga_detalle = None;
        if let Some((cuando, tarjeta, visor)) = self.vistas.get(&k)
            && fecha::ahora() - cuando < DETALLE_FRESCO
            && tarjeta.updated >= x.updated
        {
            window.focus(&visor.read(cx).foco.clone(), cx);
            self.abierta = Some(Abierta {
                tarjeta: tarjeta.clone(),
                visor: Some(visor.clone()),
                error: String::new(),
            });
            cx.notify();
            return;
        }
        self.abierta = Some(Abierta {
            tarjeta: x,
            visor: None,
            error: String::new(),
        });
        window.focus(&self.foco, cx);
        let (s, ruta) = (self.serv.clone(), format!("/api/jira/accounts/{}/issues/{clave}", self.cual));
        let t = cx.background_executor().spawn(async move { s.leer::<Detalle>(&ruta) });
        self.carga_detalle = Some(cx.spawn_in(window, async move |this, cx| {
            let r = t.await;
            this.update_in(cx, |p, window, cx| {
                match r {
                    Ok(d) => p.poner_detalle(k, d, window, cx),
                    Err(e) => {
                        if let Some(a) = &mut p.abierta {
                            a.error = format!("{e:#}");
                        }
                    }
                }
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    fn poner_detalle(&mut self, k: String, d: Detalle, window: &mut Window, cx: &mut Context<Self>) {
        let texto = d.texto();
        // Las rutas que nombra se buscan en la carpeta de quien trabaja con ella.
        let sesion = self.sesiones(&self.cual, &d.tarjeta.key).first().map(|v| v.sesion.clone());
        let sesion = sesion.unwrap_or_default();
        let serv = self.serv.clone();
        let x = cx.new(|cx| Visor::new(serv, Fuente::Suelto { texto, sesion }, false, cx).sin_cabeza());
        cx.subscribe(&x, |_, x, e: &visor::Suceso, cx| {
            if let Some(p) = e.pedido(&x) {
                cx.emit(p);
            }
        })
        .detach();
        let Some(a) = &mut self.abierta else { return };
        let mut nueva = d.tarjeta;
        if nueva.status_changed == 0 {
            nueva.status_changed = a.tarjeta.status_changed; // el detalle no siempre lo trae
        }
        a.tarjeta = nueva.clone();
        a.visor = Some(x.clone());
        if self.foco.is_focused(window) {
            window.focus(&x.read(cx).foco.clone(), cx);
        }
        self.vistas.retain(|_, (c, ..)| fecha::ahora() - *c < DETALLE_FRESCO);
        self.vistas.insert(k, (fecha::ahora(), nueva, x));
    }

    /// Una tarjeta de la que quizás solo se sabe la clave: llegó por una novedad o desde una sesión.
    pub fn abrir_clave(&mut self, n: Tarjeta, window: &mut Window, cx: &mut Context<Self>) {
        let x = self.datos.issues.iter().find(|x| x.key == n.key).cloned().unwrap_or(n);
        self.abrir(x, window, cx);
    }

    fn cerrar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.abierta = None;
        self.carga_detalle = None;
        window.focus(&self.foco(cx), cx);
        cx.notify();
    }

    fn tecla(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let vista = self.costumbre().vista;
        let en_buscador = vista != Vista::Sprint && self.buscador.read(cx).foco.is_focused(window);
        match e.keystroke.key.as_str() {
            "escape" if self.abierta.is_some() => self.cerrar(window, cx),
            "escape" if vista != Vista::Sprint && !self.buscador.read(cx).texto().is_empty() => {
                self.buscador.update(cx, |b, cx| b.poner(String::new(), cx));
                self.cargar(false, cx);
            }
            "escape" => Self::pedir(cx, |v, window, cx| v.ver_sesion(window, cx)),
            // Con algo escrito, los costados son del buscador y no llegan hasta acá.
            k @ ("up" | "down" | "left" | "right") if en_buscador && vista == Vista::Tablero => self.mover_en_tablero(k),
            k @ ("up" | "down") if en_buscador => self.tabla.mover(k == "down"),
            "enter" if en_buscador => {
                if let Some(x) = self.tabla.marcada.and_then(|i| self.datos.issues.get(i)).cloned() {
                    self.abrir(x, window, cx);
                }
            }
            "tab" if en_buscador && self.abierta.is_some() => window.focus(&self.foco(cx), cx),
            "tab" if vista != Vista::Sprint => window.focus(&self.buscador.read(cx).foco.clone(), cx),
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }
}
