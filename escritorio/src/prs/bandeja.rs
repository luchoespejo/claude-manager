//! La bandeja: los pull requests abiertos de todos los repos que se ven en GitHub. No consulta sola: pide la lista al abrirse si lo que
//! tiene es viejo, con «Actualizar» y cuando cambia lo oculto. Así no gasta la cuota de GitHub en segundo plano.
use std::{collections::HashMap, path::PathBuf};

use gpui::{
    AnyElement, App, AppContext, ClickEvent, Context, Div, Entity, EventEmitter, FocusHandle, InteractiveElement, IntoElement,
    KeyDownEvent, MouseButton, MouseDownEvent, ParentElement, Render, SharedString, StatefulInteractiveElement, Styled, Task, Window, div,
    list, prelude::FluentBuilder,
};
use serde::{Deserialize, Serialize};

use super::{Ocultos, Pr, Revisor, checks, decision, esta, estados};
use crate::{
    api::{Servidor, nulo},
    campo::{Cambio, Campo},
    derecho::Pedir,
    fecha,
    medida::med,
    menu::Item,
    piezas::{accion, caja, desplegable, estado, falla, persona, pestana},
    tabla::{self, Columna, Fila, Grupo, Medidas, Tabla, celda, que_entran},
    tema::{Tema, color},
    ventana::{Ventana, acercar, cartel, icono},
    visor::{self, Fuente, Visor},
};

const FRESCA: i64 = 15 * 60; // segundos que la lista se usa tal cual
const ANGOSTO: f32 = 860.; // con menos, los filtros van en un menú
const VISTOS: usize = 12;

const PESTANAS: [(&str, &str); 4] = [
    ("review", "Me piden revisar"),
    ("assigned", "Asignados a mí"),
    ("mine", "Míos"),
    ("all", "Todos"),
];
const GRUPOS: [(&str, &str); 4] = [
    ("repo", "Repo"),
    ("owner", "Dueño"),
    ("review", "Estado de revisión"),
    ("none", "Sin agrupar"),
];
const fn columna(id: &'static str, titulo: &'static str, ancho: f32) -> Columna {
    Columna { id, titulo, ancho }
}
const COLUMNAS: [Columna; 9] = [
    columna("review", "Revisión", 130.),
    columna("checks", "Checks", 90.),
    columna("reviewers", "Revisores", 120.),
    columna("author", "Autor", 110.),
    columna("updated", "Actualizado", 92.),
    columna("assignees", "Asignados", 92.),
    columna("labels", "Etiquetas", 150.),
    columna("base", "Destino", 110.),
    columna("size", "Tamaño", 96.),
];
const DE_FABRICA: [&str; 6] = ["review", "checks", "reviewers", "author", "updated", "assignees"];

/// Cómo se mira la bandeja. Es de esta máquina.
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Costumbre {
    pub pestana: String,
    pub agrupar: String,
    pub columnas: Vec<String>,
    pub metodo: String, // de merge
    pub borrar_rama: bool,
}
impl Default for Costumbre {
    fn default() -> Self {
        Self {
            pestana: "review".into(),
            agrupar: "repo".into(),
            columnas: DE_FABRICA.map(String::from).into(),
            metodo: "merge".into(),
            borrar_rama: true,
        }
    }
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Datos {
    viewer: String,
    #[serde(deserialize_with = "nulo")]
    owners: Vec<String>,
    #[serde(deserialize_with = "nulo")]
    prs: Vec<Pr>,
    truncated: bool,
    error: String,
    at: i64, // milisegundos
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Ajustes {
    prs: Ocultos,
    #[serde(rename = "prReviewers", deserialize_with = "nulo")]
    revisores: Vec<Revisor>,
    #[serde(rename = "defaultCwd")]
    carpeta: String,
}

/// La última lista queda guardada: al abrir se ve en el acto y se actualiza atrás. GitHub tarda unos 4 segundos.
fn guardada() -> Option<PathBuf> {
    crate::ventana::archivo_propio("prs")
}

pub struct Bandeja {
    serv: Servidor,
    pub buscador: Entity<Campo>,
    pub ancho: f32, // lo pone la ventana antes de dibujar
    pub costumbre: Costumbre,
    datos: Datos,
    ajustes: Ajustes,
    tabla: Tabla,
    abierto: Option<(Pr, Entity<Visor>)>,
    vistos: HashMap<String, Entity<Visor>>, // por PR y fecha: si no cambió, reabrirlo no vuelve a GitHub
    foco: FocusHandle,
    carga: Option<Task<()>>,
}
impl EventEmitter<Pedir> for Bandeja {}

impl Bandeja {
    pub fn new(serv: Servidor, costumbre: Costumbre, cx: &mut Context<Self>) -> Self {
        cx.observe_global::<Tema>(|v, _| v.tabla.estado.remeasure()).detach(); // con otro zoom cambian los altos
        let buscador = cx.new(|cx| Campo::new(tr!("Buscar por título, número, rama, repo o autor"), cx));
        cx.subscribe(&buscador, |b: &mut Self, _, _: &Cambio, cx| b.armar(false, cx))
            .detach();
        let datos = guardada().and_then(|p| std::fs::read(p).ok());
        let mut b = Self {
            serv,
            buscador,
            ancho: 0.,
            costumbre,
            datos: datos.and_then(|d| serde_json::from_slice(&d).ok()).unwrap_or_default(),
            ajustes: Ajustes::default(),
            tabla: Tabla::new(),
            abierto: None,
            vistos: HashMap::new(),
            foco: cx.focus_handle(),
            carga: None,
        };
        b.armar(false, cx);
        // El número de la lista de la izquierda sale de acá: si la bandeja se usa, que no arranque con lo de ayer.
        if b.datos.at > 0 {
            b.mostrar(cx);
        } else {
            b.leer_ajustes(cx);
        }
        b
    }

    pub fn me_piden(&self) -> usize {
        self.datos.prs.iter().filter(|p| p.to_review).count()
    }

    /// La carpeta de las sesiones nuevas, si se eligió una en Ajustes.
    pub fn carpeta(&self) -> &str {
        &self.ajustes.carpeta
    }

    /// Los revisores se usan también desde el panel de una sesión, sin haber abierto la bandeja.
    pub fn leer_ajustes(&self, cx: &mut Context<Self>) {
        let s = self.serv.clone();
        let t = cx.background_executor().spawn(async move { s.leer::<Ajustes>("/api/settings") });
        cx.spawn(async move |this, cx| {
            if let Ok(a) = t.await {
                this.update(cx, |b, _| b.ajustes = a).ok();
            }
        })
        .detach();
    }

    /// Quién recibe lo que se escribe.
    pub fn foco(&self, cx: &App) -> FocusHandle {
        match &self.abierto {
            Some((_, x)) => x.read(cx).foco.clone(),
            None => self.buscador.read(cx).foco.clone(),
        }
    }

    pub fn duenos(&self) -> &[String] {
        &self.datos.owners
    }

    pub fn ocultos(&self) -> &Ocultos {
        &self.ajustes.prs
    }

    /// Cuántos PRs abiertos se conocen de cada repo.
    pub fn abiertos(&self) -> HashMap<String, usize> {
        let mut m = HashMap::new();
        for p in &self.datos.prs {
            *m.entry(p.repo.clone()).or_default() += 1;
        }
        m
    }

    pub fn revisores(&self) -> Vec<Revisor> {
        match self.ajustes.revisores.as_slice() {
            [] => vec![Revisor::estandar()],
            r => r.to_vec(),
        }
    }

    /// Al ponerla a la vista.
    pub fn mostrar(&mut self, cx: &mut Context<Self>) {
        if self.carga.is_none() || fecha::ahora() - self.datos.at / 1000 > FRESCA {
            self.cargar(false, cx);
        }
    }

    pub fn cargar(&mut self, de_nuevo: bool, cx: &mut Context<Self>) {
        let s = self.serv.clone();
        let t = cx.background_executor().spawn(async move {
            let ajustes = s.leer::<Ajustes>("/api/settings");
            let datos = s.leer::<Datos>(if de_nuevo { "/api/prs?refresh=1" } else { "/api/prs" });
            if let (Ok(d), Some(p)) = (&datos, guardada())
                && d.error.is_empty()
            {
                p.parent().map(std::fs::create_dir_all);
                std::fs::write(p, serde_json::to_vec(d).unwrap_or_default()).ok();
            }
            (ajustes, datos)
        });
        self.carga = Some(cx.spawn(async move |this, cx| {
            let (ajustes, datos) = t.await;
            this.update(cx, |b, cx| {
                if let Ok(a) = ajustes {
                    b.ajustes = a;
                }
                b.poner(
                    datos.unwrap_or_else(|e| Datos {
                        error: format!("{e:#}"),
                        ..Default::default()
                    }),
                    cx,
                );
                b.carga = Some(Task::ready(()));
            })
            .ok();
        }));
        cx.notify();
    }

    fn cargando(&self) -> bool {
        self.carga.as_ref().is_some_and(|c| !c.is_ready())
    }

    fn poner(&mut self, d: Datos, cx: &mut Context<Self>) {
        if !d.error.is_empty() && d.prs.is_empty() {
            self.datos.error = d.error; // lo de antes se sigue viendo, con el aviso
        } else {
            let marcado = self.tabla.marcada.and_then(|i| self.datos.prs.get(i)).map(Pr::clave);
            self.datos = d;
            self.tabla.marcada = marcado.and_then(|c| self.datos.prs.iter().position(|p| p.clave() == c));
            if let Some((p, _)) = &mut self.abierto
                && let Some(n) = self.datos.prs.iter().find(|n| n.clave() == p.clave())
            {
                *p = n.clone();
            }
        }
        self.armar(true, cx);
    }

    fn entra(&self, pestana: &str, p: &Pr) -> bool {
        match pestana {
            "review" => p.to_review,
            "assigned" => p.assigned,
            "mine" => p.mine,
            _ => true,
        }
    }

    fn armar(&mut self, misma: bool, cx: &mut Context<Self>) {
        let q = self.buscador.read(cx).texto().trim().trim_start_matches('#').to_lowercase();
        let pasa = |p: &Pr| {
            q.is_empty()
                || p.number.to_string() == q
                || [&p.title, &p.repo, &p.head, &p.author]
                    .iter()
                    .any(|x| x.to_lowercase().contains(&q))
        };
        let por = self.costumbre.agrupar.as_str();
        let mut grupos: Vec<(Grupo, Vec<usize>)> = vec![];
        for (i, p) in self.datos.prs.iter().enumerate() {
            if !self.entra(&self.costumbre.pestana, p) || !pasa(p) {
                continue;
            }
            let titulo = match por {
                "owner" => p.owner.as_str(),
                "none" => "",
                "review" => match (p.draft, p.review.as_str()) {
                    (true, _) => tr!("Borradores"),
                    (_, "approved") => tr!("Aprobados"),
                    (_, "changes") => tr!("Con cambios pedidos"),
                    (_, "required") => tr!("Falta revisión"),
                    _ => tr!("Sin decisión"),
                },
                _ => &p.repo,
            };
            match grupos.iter_mut().find(|(g, _)| g.titulo == titulo) {
                Some((g, v)) => {
                    g.cuantas += 1;
                    v.push(i);
                }
                None => {
                    let g = Grupo {
                        clave: format!("{por}:{titulo}"),
                        titulo: titulo.to_string().into(),
                        cuantas: 1,
                        color: None,
                    };
                    grupos.push((g, vec![i]));
                }
            }
        }
        self.tabla.armar(grupos, misma);
        cx.notify();
    }

    fn pedir(cx: &mut Context<Self>, hace: impl Fn(&mut Ventana, &mut Window, &mut Context<Ventana>) + 'static) {
        cx.emit(Pedir::new(hace));
    }

    /// Cambia cómo se mira y lo recuerda.
    pub fn acomodar(&mut self, cambio: impl FnOnce(&mut Costumbre), cx: &mut Context<Self>) {
        cambio(&mut self.costumbre);
        self.armar(false, cx);
        Self::pedir(cx, |v, _, cx| v.guardar_bandeja(cx));
    }

    pub fn ocultar(&mut self, cambio: impl FnOnce(&mut Ocultos), cx: &mut Context<Self>) {
        cambio(&mut self.ajustes.prs);
        let (este, cuerpo) = (cx.weak_entity(), serde_json::json!({"prs": self.ajustes.prs}));
        Self::pedir(cx, move |v, _, cx| {
            let (s, este, cuerpo) = (v.servidor(), este.clone(), cuerpo.clone());
            let t = cx
                .background_executor()
                .spawn(async move { s.enviar("PUT", "/api/settings", cuerpo) });
            cx.spawn(async move |v, cx| {
                let r = t.await;
                // También si falló: así se vuelve a ver lo que de verdad quedó guardado.
                este.update(cx, |b, cx| b.cargar(false, cx)).ok();
                if let Err(e) = r {
                    v.update(cx, |v, cx| v.avisar(trf!("No se pudo guardar: {e:#}", "Couldn't save: {e:#}"), cx))
                        .ok();
                }
            })
            .detach();
        });
    }

    pub fn abrir(&mut self, p: Pr, window: &mut Window, cx: &mut Context<Self>) {
        let clave = format!("{}@{}", p.clave(), p.updated);
        if !self.vistos.contains_key(&clave) {
            if self.vistos.len() >= VISTOS {
                self.vistos.clear();
            }
            let f = Fuente::Pr {
                ruta: p.ruta(),
                titulo: p.title.clone(),
                url: p.url.clone(),
                sesion: String::new(),
            };
            let serv = self.serv.clone();
            let x = cx.new(|cx| Visor::new(serv, f, false, cx).sin_cabeza());
            cx.subscribe(&x, |_, x, e: &visor::Suceso, cx| {
                if let Some(p) = e.pedido(&x) {
                    cx.emit(p);
                }
            })
            .detach();
            self.vistos.insert(clave.clone(), x);
        }
        self.tabla.marcada = self.datos.prs.iter().position(|x| x.clave() == p.clave());
        let x = self.vistos[&clave].clone();
        window.focus(&x.read(cx).foco.clone(), cx);
        self.abierto = Some((p, x));
        cx.notify();
    }

    pub fn cerrar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.abierto = None;
        window.focus(&self.buscador.read(cx).foco.clone(), cx);
        cx.notify();
    }

    fn tecla(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let en_buscador = self.buscador.read(cx).foco.is_focused(window);
        match e.keystroke.key.as_str() {
            "escape" if self.abierto.is_some() => self.cerrar(window, cx),
            "escape" if !self.buscador.read(cx).texto().is_empty() => {
                self.buscador.update(cx, |b, cx| b.poner(String::new(), cx));
                self.armar(false, cx);
            }
            "escape" => Self::pedir(cx, |v, window, cx| v.ver_sesion(window, cx)),
            k @ ("up" | "down") if en_buscador => self.tabla.mover(k == "down"),
            "enter" if en_buscador => {
                if let Some(p) = self.tabla.marcada.and_then(|i| self.datos.prs.get(i)).cloned() {
                    self.abrir(p, window, cx);
                }
            }
            "tab" if en_buscador => {
                if let Some((_, x)) = &self.abierto {
                    window.focus(&x.read(cx).foco.clone(), cx);
                }
            }
            "tab" => window.focus(&self.buscador.read(cx).foco.clone(), cx),
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    // ---------------------------------------------------------------- dibujo

    fn quien(&self, login: &str) -> String {
        match login {
            "" => "—".into(),
            l if l.eq_ignore_ascii_case(&self.datos.viewer) => tr!("vos", "you").into(),
            l => l.into(),
        }
    }

    fn cabeza(&self, cx: &mut Context<Self>) -> Div {
        let t = cx.global::<Tema>();
        let d = &self.datos;
        let cuando = match (self.cargando(), d.at) {
            (true, _) => tr!("Consultando GitHub…").to_string(),
            (_, 0) => String::new(),
            (_, at) => trf!("Actualizado {}", "Updated {}", fecha::hace(at / 1000)),
        };
        let agrupar = GRUPOS.iter().find(|g| g.0 == self.costumbre.agrupar).unwrap_or(&GRUPOS[0]).1;
        let visibles = d.owners.iter().filter(|o| !esta(&self.ajustes.prs.owners, o)).count();
        let (escondidos, total) = (self.ajustes.prs.repos.len(), d.owners.len());
        let que_se_ve = match (visibles == total, escondidos, self.ajustes.prs.only.is_empty()) {
            (true, 0, true) => tr!("todos", "all").to_string(),
            (true, 1, true) => tr!("todos menos 1 repo").into(),
            (true, n, true) => trf!("todos menos {n} repos", "all but {n} repos"),
            (true, ..) => tr!("elegidos", "chosen").into(),
            _ => trf!("{visibles} de {total}", "{visibles} of {total}"),
        };
        tabla::cabecera("Pull requests", None, cuando, t)
            .child(
                desplegable("pr-duenos", "Repos:", que_se_ve, t).on_click(cx.listener(|b, e: &ClickEvent, _, cx| {
                    let (items, donde) = (b.items_duenos(cx), e.position());
                    Self::pedir(cx, move |v, window, cx| {
                        v.abrir_menu(tr!("De quién se ven los pull requests").into(), items.clone(), donde, window, cx)
                    });
                })),
            )
            .child(
                desplegable("pr-agrupar", tr!("Agrupar:"), tr!(agrupar), t).on_click(cx.listener(|b, e: &ClickEvent, _, cx| {
                    let este = cx.weak_entity();
                    let items: Vec<Item> = GRUPOS
                        .iter()
                        .map(|(id, texto)| {
                            let este = este.clone();
                            let elegir = move |_: &mut Ventana, _: &mut Window, cx: &mut Context<Ventana>| {
                                este.update(cx, |b, cx| b.acomodar(|c| c.agrupar = id.to_string(), cx)).ok();
                            };
                            Item::new(tr!(texto), elegir).marcado(b.costumbre.agrupar == *id)
                        })
                        .collect();
                    let donde = e.position();
                    Self::pedir(cx, move |v, window, cx| {
                        v.abrir_menu(tr!("Agrupar por").into(), items.clone(), donde, window, cx)
                    });
                })),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .gap_1()
                    .child(
                        accion("pr-columnas", "columnas", t.apagado, t)
                            .tooltip(cartel(tr!("Qué columnas se ven")))
                            .on_click(cx.listener(|b, e: &ClickEvent, _, cx| {
                                let (items, donde) = (b.items_columnas(cx), e.position());
                                Self::pedir(cx, move |v, window, cx| {
                                    v.abrir_menu(tr!("Columnas, si entran").into(), items.clone(), donde, window, cx)
                                });
                            })),
                    )
                    .child(
                        accion("pr-actualizar", "reiniciar", t.apagado, t)
                            .tooltip(cartel(tr!("Volver a consultar GitHub")))
                            .on_click(cx.listener(|b, _, _, cx| b.cargar(true, cx))),
                    )
                    .child(
                        accion("pr-volver", "cerrar", t.apagado, t)
                            .tooltip(cartel(tr!("Volver a la sesión (Esc)")))
                            .on_click(cx.listener(|_, _, _, cx| Self::pedir(cx, |v, window, cx| v.ver_sesion(window, cx)))),
                    ),
            )
    }

    fn items_columnas(&self, cx: &Context<Self>) -> Vec<Item> {
        let este = cx.weak_entity();
        COLUMNAS
            .iter()
            .map(|c| {
                let este = este.clone();
                let alternar = move |_: &mut Ventana, _: &mut Window, cx: &mut Context<Ventana>| {
                    let cambio = |x: &mut Costumbre| super::alternar(&mut x.columnas, c.id);
                    este.update(cx, |b, cx| b.acomodar(cambio, cx)).ok();
                };
                Item::new(tr!(c.titulo), alternar).marcado(esta(&self.costumbre.columnas, c.id))
            })
            .collect()
    }

    fn items_duenos(&self, cx: &Context<Self>) -> Vec<Item> {
        let este = cx.weak_entity();
        let mut v: Vec<Item> = vec![];
        for d in &self.datos.owners {
            let (este, dueno) = (este.clone(), d.clone());
            let alternar = move |_: &mut Ventana, _: &mut Window, cx: &mut Context<Ventana>| {
                este.update(cx, |b, cx| b.ocultar(|o| super::alternar(&mut o.owners, &dueno), cx))
                    .ok();
            };
            v.push(Item::new(d.clone(), alternar).marcado(!esta(&self.ajustes.prs.owners, d)));
        }
        let elegir = Item::new(tr!("Elegir los repos…"), |v, window, cx| v.elegir_repos(window, cx)).icono("repo");
        v.push(if v.is_empty() { elegir.apagado(true) } else { elegir.raya() });
        let escondidos: Vec<Item> = self
            .ajustes
            .prs
            .repos
            .iter()
            .map(|r| {
                let (este, repo) = (este.clone(), r.clone());
                Item::new(r.clone(), move |_, _, cx| {
                    este.update(cx, |b, cx| b.ocultar(|o| super::alternar(&mut o.repos, &repo), cx))
                        .ok();
                })
            })
            .collect();
        let hay = !escondidos.is_empty();
        v.push(Item::sub(tr!("Volver a mostrar"), escondidos).icono("ojo").apagado(!hay));
        v
    }

    fn pestanas(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let t = cx.global::<Tema>();
        let cada = PESTANAS.iter().map(|(id, texto)| {
            let n = self.datos.prs.iter().filter(|p| self.entra(id, p)).count();
            let c = if *id == "review" && n > 0 { acercar(t.aviso, t) } else { t.apagado };
            pestana(tr!(texto), self.costumbre.pestana == *id, t)
                .flex_none()
                .gap(med(6.))
                .child(div().text_size(med(12.)).text_color(c).child(n.to_string()))
                .on_click(cx.listener(|b, _, _, cx| b.acomodar(|c| c.pestana = id.to_string(), cx)))
        });
        let elegir: AnyElement = if self.ancho < ANGOSTO {
            let cual = PESTANAS.iter().find(|p| p.0 == self.costumbre.pestana).unwrap_or(&PESTANAS[0]).1;
            desplegable("pr-filtro", "", tr!(cual), t)
                .on_click(cx.listener(|b, e: &ClickEvent, _, cx| {
                    let (este, donde) = (cx.weak_entity(), e.position());
                    let items: Vec<Item> = PESTANAS
                        .iter()
                        .map(|(id, texto)| {
                            let este = este.clone();
                            Item::new(tr!(texto), move |_, _, cx| {
                                este.update(cx, |b, cx| b.acomodar(|c| c.pestana = id.to_string(), cx)).ok();
                            })
                            .marcado(b.costumbre.pestana == *id)
                        })
                        .collect();
                    Self::pedir(cx, move |v, window, cx| {
                        v.abrir_menu(tr!("Qué pull requests se ven").into(), items.clone(), donde, window, cx)
                    });
                }))
                .into_any_element()
        } else {
            div().flex().h_full().gap_5().children(cada).into_any_element()
        };
        tabla::barra(t)
            .child(elegir)
            .child(div().flex_1())
            .child(
                div()
                    .flex()
                    .w(med(320.))
                    .min_w(med(140.))
                    .child(caja(&self.buscador, false, window, cx)),
            )
    }

    fn celda(&self, c: &Columna, p: &Pr, t: &Tema) -> Div {
        let d = celda(c.ancho)
            .flex()
            .items_center()
            .gap_1()
            .text_size(med(12.5))
            .text_color(t.apagado);
        let texto = |d: Div, x: String| d.child(div().min_w_0().truncate().child(x));
        match c.id {
            "author" => texto(d, self.quien(&p.author)),
            "updated" => texto(d, fecha::hace_iso(&p.updated)),
            "base" => texto(d, p.base.clone()),
            "size" => d
                .child(div().text_color(acercar(t.bien, t)).child(format!("+{}", p.additions)))
                .child(div().text_color(acercar(t.mal, t)).child(format!("−{}", p.deletions))),
            "checks" => match checks(&p.checks, t) {
                Some((ic, x, c)) => d.child(icono(ic, c)).child(div().text_color(acercar(c, t)).child(x)),
                None => d.text_color(t.tenue).child(tr!("Sin checks")),
            },
            "review" => {
                let e = estados(p.draft, &p.review, p.mergeable == "conflicts", t);
                // Lo más grave va último y es lo que decide: con poco lugar se muestra eso.
                match e.last() {
                    Some((x, c)) => d.child(estado(x.clone(), *c, t)),
                    None => d.text_color(t.tenue).child("—"),
                }
            }
            "labels" => d.children(
                p.labels
                    .iter()
                    .take(2)
                    .map(|l| estado(l.name.clone(), color(&format!("#{}", l.color), t.apagado), t)),
            ),
            id => {
                let revisan = id == "reviewers";
                let gente = if revisan { &p.reviewers } else { &p.assignees };
                if gente.is_empty() {
                    return d.text_color(t.tenue).child("—");
                }
                let entran = if gente.len() > 4 { 3 } else { 4 };
                d.children(gente.iter().take(entran).enumerate().map(|(i, x)| {
                    let (que, c) = if revisan { decision(&x.state, t) } else { ("", t.acento) };
                    let quien = if x.name.is_empty() { &x.login } else { &x.name };
                    let ayuda = if que.is_empty() { quien.clone() } else { format!("{quien}: {que}") };
                    persona(quien, c, t)
                        .id(SharedString::from(format!("{id}-{}-{i}", p.clave())))
                        .tooltip(cartel(ayuda))
                }))
                .when(gente.len() > entran, |d| d.child(format!("+{}", gente.len() - entran)))
            }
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
                let (clave, repo) = (self.tabla.grupos[*g].clave.clone(), self.tabla.grupos[*g].titulo.clone());
                let por_repo = self.costumbre.agrupar == "repo";
                return self
                    .tabla
                    .cabeza(*g, t)
                    .on_click(cx.listener(move |b, _, _, cx| {
                        b.tabla.plegar(&clave);
                        b.armar(true, cx);
                    }))
                    .when(por_repo, |d| {
                        d.on_mouse_down(
                            MouseButton::Right,
                            cx.listener(move |_, e: &MouseDownEvent, _, cx| {
                                let (este, r, donde) = (cx.weak_entity(), repo.clone(), e.position);
                                let ocultar = Item::new(tr!("Ocultar este repo"), move |_, _, cx| {
                                    este.update(cx, |b, cx| b.ocultar(|o| o.ocultar(&r), cx)).ok();
                                });
                                let (titulo, items) = (repo.to_string(), vec![ocultar.icono("ojo")]);
                                Self::pedir(cx, move |v, window, cx| {
                                    v.abrir_menu(titulo.clone(), items.clone(), donde, window, cx)
                                });
                            }),
                        )
                    })
                    .into_any_element();
            }
        };
        let p = &self.datos.prs[i];
        let elegidas = COLUMNAS.iter().filter(|c| esta(&self.costumbre.columnas, c.id));
        let abierto = self.abierto.as_ref().is_some_and(|(a, _)| a.clave() == p.clave());
        let rama = match self.costumbre.agrupar.as_str() {
            "repo" => format!("{} → {}", p.head, p.base),
            _ => format!("{} · {} → {}", p.repo, p.head, p.base),
        };
        let (abre, menu) = (p.clone(), p.clone());
        tabla::renglon(("pr", i), abierto, self.tabla.marcada == Some(i), t)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(div().flex_none().text_color(t.apagado).child(format!("#{}", p.number)))
                            .child(div().min_w_0().truncate().child(p.title.clone())),
                    )
                    .child(div().truncate().text_size(med(12.)).text_color(t.apagado).child(rama)),
            )
            .children(que_entran(elegidas, ancho).into_iter().map(|c| self.celda(c, p, t)))
            .on_click(cx.listener(move |b, _, window, cx| b.abrir(abre.clone(), window, cx)))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |_, e: &MouseDownEvent, _, cx| {
                    let (p, donde) = (menu.clone(), e.position);
                    Self::pedir(cx, move |v, window, cx| v.menu_pr(&p, donde, window, cx));
                }),
            )
            .into_any_element()
    }

    fn lista(&self, ancho: f32, cx: &mut Context<Self>) -> Div {
        let t = cx.global::<Tema>();
        let d = &self.datos;
        let error = (!d.error.is_empty()).then(|| falla(trf!("No se pudo consultar GitHub: {}", "Couldn't reach GitHub: {}", d.error), t));
        let caja = div().flex().flex_col().h_full().children(error);
        if self.tabla.filas.is_empty() {
            let buscando = !self.buscador.read(cx).texto().trim().is_empty();
            let todos_ocultos = !d.owners.is_empty() && d.owners.iter().all(|o| esta(&self.ajustes.prs.owners, o));
            let nada = match self.costumbre.pestana.as_str() {
                _ if d.at == 0 && self.cargando() => tr!("Consultando GitHub…"),
                _ if d.at == 0 => tr!("Todavía no se pudo traer nada."),
                _ if buscando => tr!("Ningún pull request coincide con la búsqueda."),
                "review" => tr!("Nadie te pidió revisión en los repos que se ven."),
                "all" if todos_ocultos => tr!("Todos los dueños están ocultos. Se eligen arriba, en «Repos»."),
                _ => tr!("No hay pull requests abiertos acá."),
            };
            return caja.child(div().px_5().py_4().text_color(t.apagado).child(nada));
        }
        let elegidas = COLUMNAS.iter().filter(|c| esta(&self.costumbre.columnas, c.id));
        let faltan = (d.truncated && self.costumbre.pestana == "all").then(|| {
            tabla::al_pie(
                tr!("Algún dueño tiene más de 50 abiertos: de cada uno se ven los 50 más recientes."),
                t,
            )
        });
        caja.child(tabla::titulos("Pull request", &que_entran(elegidas, ancho), t))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .child(list(self.tabla.estado.clone(), cx.processor(move |b, i, _, cx| b.fila(i, ancho, cx))).size_full()),
            )
            .children(faltan)
    }

    fn detalle(&self, p: &Pr, x: &Entity<Visor>, solo: bool, cx: &mut Context<Self>) -> Div {
        let t = cx.global::<Tema>();
        let boton = |id: &'static str, ic: &'static str, ayuda: &'static str| accion(id, ic, t.apagado, t).tooltip(cartel(ayuda));
        let (u1, u2) = (p.url.clone(), p.url.clone());
        let chips = estados(p.draft, &p.review, p.mergeable == "conflicts", t);
        let del_checks = checks(&p.checks, t).map(|(ic, x, c)| {
            let texto = format!("Checks: {}", x.to_lowercase());
            div()
                .flex()
                .items_center()
                .gap_1()
                .text_color(acercar(c, t))
                .child(icono(ic, c))
                .child(texto)
        });
        let volver = solo.then(|| {
            boton("pr-lista", "izquierda", tr!("Volver a la lista (Esc)")).on_click(cx.listener(|b, _, window, cx| b.cerrar(window, cx)))
        });
        let cabeza = tabla::cabeza_detalle(t)
            .child(
                tabla::titulo_detalle(p.title.clone(), volver)
                    .child(
                        boton("pr-link", "copiar", tr!("Copiar el link")).on_click(cx.listener(move |_, _, _, cx| {
                            let u = u1.clone();
                            Self::pedir(cx, move |v, _, cx| v.copiar(&u, cx));
                        })),
                    )
                    .child(
                        boton("pr-web", "afuera", tr!("Abrir en GitHub")).on_click(cx.listener(move |_, _, _, cx| {
                            let u = u2.clone();
                            Self::pedir(cx, move |v, _, cx| v.abrir_en("browser", &u, cx));
                        })),
                    )
                    .when(!solo, |d| {
                        d.child(
                            boton("pr-cerrar", "cerrar", tr!("Cerrar el detalle (Esc)"))
                                .on_click(cx.listener(|b, _, window, cx| b.cerrar(window, cx))),
                        )
                    }),
            )
            .child(div().text_color(t.apagado).child(trf!(
                "{} #{} · de {} · {} → {} · {}",
                "{} #{} · by {} · {} → {} · {}",
                p.repo,
                p.number,
                self.quien(&p.author),
                p.head,
                p.base,
                fecha::hace_iso(&p.updated)
            )))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .children(chips.into_iter().map(|(x, c)| estado(x, c, t)))
                    .children(del_checks)
                    .child(div().text_color(acercar(t.bien, t)).child(format!("+{}", p.additions)))
                    .child(div().text_color(acercar(t.mal, t)).child(format!("−{}", p.deletions)))
                    .children(
                        p.labels
                            .iter()
                            .map(|l| estado(l.name.clone(), color(&format!("#{}", l.color), t.apagado), t)),
                    ),
            )
            .child(gente(tr!("Revisores"), &p.reviewers, tr!("Nadie todavía"), t))
            .when(!p.assignees.is_empty(), |d| d.child(gente(tr!("Asignados"), &p.assignees, "", t)))
            .child(self.que_hacer(p, cx));
        div()
            .flex()
            .flex_col()
            .h_full()
            .child(cabeza)
            .child(div().flex_1().min_h_0().child(x.clone()))
    }
}

impl Bandeja {
    fn que_hacer(&self, p: &Pr, cx: &Context<Self>) -> Div {
        let t = cx.global::<Tema>();
        let (revisar, decidir) = (p.clone(), p.clone());
        div()
            .flex()
            .gap_2()
            .pt_2()
            .child(
                desplegable("pr-revisar", "", tr!("Revisar con Claude"), t)
                    .border_color(t.acento)
                    .on_click(cx.listener(move |_, e: &ClickEvent, _, cx| {
                        let (p, donde) = (revisar.clone(), e.position());
                        Self::pedir(cx, move |v, window, cx| {
                            let items = v.items_revisar(&p, cx);
                            v.abrir_menu(tr!("Abrir una sesión que lo revise").into(), items, donde, window, cx)
                        });
                    })),
            )
            .child(
                desplegable("pr-decidir", "", tr!("Responder en GitHub"), t).on_click(cx.listener(move |_, e: &ClickEvent, _, cx| {
                    let (p, donde) = (decidir.clone(), e.position());
                    Self::pedir(cx, move |v, window, cx| {
                        v.abrir_menu(tr!("Con tu usuario de GitHub").into(), v.items_decidir(&p), donde, window, cx)
                    });
                })),
            )
    }
}

/// Personas con lo que decidió cada una, si ya decidió.
fn gente(rotulo: &'static str, v: &[super::Persona], nadie: &'static str, t: &Tema) -> Div {
    let d = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x_3()
        .gap_y_1()
        .child(div().w(med(76.)).flex_none().text_color(t.apagado).child(rotulo));
    if v.is_empty() {
        return d.child(div().text_color(t.tenue).child(nadie));
    }
    d.children(v.iter().map(|x| {
        let (que, c) = decision(&x.state, t);
        div()
            .flex()
            .gap_1()
            .child(if x.name.is_empty() { x.login.clone() } else { x.name.clone() })
            .when(!que.is_empty(), |d| d.child(div().text_color(acercar(c, t)).child(que)))
    }))
}

impl Render for Bandeja {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let abierto = self.abierto.clone();
        let m = Medidas::new(self.ancho, abierto.is_some());
        let lista = m.lista.map(|ancho| self.lista(ancho, cx));
        let detalle = abierto.map(|(p, x)| self.detalle(&p, &x, m.lista.is_none(), cx));
        let (cabeza, pestanas) = (self.cabeza(cx), self.pestanas(window, cx));
        let t = cx.global::<Tema>();
        tabla::pantalla(cabeza, pestanas, lista, detalle, &m, t)
            .track_focus(&self.foco)
            .on_key_down(cx.listener(Self::tecla))
    }
}
