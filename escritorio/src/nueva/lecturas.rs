//! Lo que el formulario le pide al servidor para ayudar a elegir: carpetas, conversaciones y planes de las cuentas.
use gpui::{AppContext, Context};

use super::{Carpetas, Chat, CuentaJira, Nueva, PAGINA, Vista, partir, unir};
use crate::{
    api::{Ajustes, Plan, Servidor},
    selector::{Opcion, Selector},
    ventana::corta,
};

const VECINAS: usize = 12; // carpetas madre que se leen al abrir
const CHATS: usize = 300;

impl Nueva {
    /// Pide algo al servidor sin frenar la ventana. Si falla no pasa nada: son datos de ayuda, no hacen falta para crear.
    pub(super) fn traer<T: Send + 'static>(
        &self,
        pedir: impl FnOnce(Servidor) -> Option<T> + Send + 'static,
        poner: impl FnOnce(&mut Self, T, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        let serv = self.serv.clone();
        let t = cx.background_executor().spawn(async move { pedir(serv) });
        cx.spawn(async move |this, cx| {
            if let Some(r) = t.await {
                this.update(cx, |n, cx| {
                    poner(n, r, cx);
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    /// Lo que hay al lado de las carpetas en uso, para encontrar por el nombre un proyecto que no tiene ninguna sesión.
    pub(super) fn leer_vecinas(&self, cx: &mut Context<Self>) {
        let mut madres: Vec<String> = vec![];
        for (m, _) in self.conocidas.iter().filter_map(|c| partir(&c.ruta)) {
            if !madres.iter().any(|x| x == m) {
                madres.push(m.to_string());
            }
        }
        madres.truncate(VECINAS);
        let pedir = move |s: Servidor| {
            let leer = |m: &String| Some((m.clone(), s.leer_con::<Carpetas>("/api/dirs", &[("path", m)]).ok()?));
            let rutas = madres
                .iter()
                .filter_map(leer)
                .flat_map(|(m, c)| c.dirs.into_iter().map(move |d| unir(&m, &d)));
            Some(rutas.collect::<Vec<_>>())
        };
        self.traer(
            pedir,
            |n, r, _| n.vecinas = r.into_iter().filter(|r| !n.conocidas.iter().any(|c| c.ruta == *r)).collect(),
            cx,
        );
    }

    pub(super) fn leer_planes(&self, cx: &mut Context<Self>) {
        let nombres: Vec<String> = self.cuentas.iter().map(|c| c.name.clone()).collect();
        self.traer(
            move |s| {
                Some(
                    nombres
                        .iter()
                        .map(|n| s.leer::<Plan>(&format!("/api/profiles/{n}/auth")).unwrap_or_default())
                        .collect(),
                )
            },
            |n, planes: Vec<Plan>, cx| n.poner_cuentas(&planes, cx),
            cx,
        );
    }

    pub(super) fn leer_jira(&self, cx: &mut Context<Self>) {
        self.traer(
            |s| s.leer::<Vec<CuentaJira>>("/api/jira/accounts").ok().filter(|c| !c.is_empty()),
            |n, cuentas, cx| {
                let o = cuentas.iter().map(|c| Opcion::new(&c.id, &c.name)).collect();
                n.jira_cuenta = Some(cx.new(|cx| Selector::new(o, "", cx)));
            },
            cx,
        );
    }

    pub(super) fn leer_inicio(&self, cx: &mut Context<Self>) {
        self.traer(
            |s| s.leer::<Ajustes>("/api/settings").ok(),
            |n, a, cx| {
                n.inicio = corta(&a.default_cwd);
                if n.vista != Vista::Explorar {
                    let lugar = if n.inicio.is_empty() { "~".into() } else { n.inicio.clone() };
                    n.ir_a(lugar, cx);
                }
            },
            cx,
        );
    }

    /// Dónde se trabajó últimamente, aunque la sesión ya esté cerrada: sale de las conversaciones guardadas.
    pub(super) fn leer_recientes(&self, cx: &mut Context<Self>) {
        let pedir = |s: Servidor| {
            let chats = |desde: usize| s.leer_con::<Vec<Chat>>("/api/m/chats", &[("offset", &desde.to_string())]);
            let mut rutas: Vec<String> = vec![];
            for c in [0, PAGINA, PAGINA * 2].into_iter().filter_map(|d| chats(d).ok()).flatten() {
                let r = corta(&c.path);
                if !rutas.contains(&r) {
                    rutas.push(r);
                }
            }
            Some(rutas)
        };
        let poner = |n: &mut Self, r: Vec<String>, cx: &mut Context<Self>| {
            n.recientes = r.into_iter().filter(|r| !n.conocidas.iter().any(|c| c.ruta == *r)).collect();
            // Sin nada reciente esta lista está vacía: se muestran las carpetas de la PC, salvo que ya se haya elegido algo.
            let nada = n.recientes.is_empty() && n.conocidas.is_empty();
            if nada && n.vista == Vista::EnUso && n.carpeta == "~" && n.filtro(cx).is_empty() {
                n.entrar(if n.inicio.is_empty() { "~".into() } else { n.inicio.clone() }, cx);
            }
        };
        self.traer(pedir, poner, cx);
    }

    pub(super) fn leer_chats(&self, cx: &mut Context<Self>) {
        let pedir = |s: Servidor| {
            let mut todos: Vec<Chat> = vec![];
            while todos.len() < CHATS {
                let r = s.leer_con::<Vec<Chat>>("/api/m/chats", &[("offset", &todos.len().to_string())]);
                let pagina = r.unwrap_or_default();
                let ultima = pagina.len() < PAGINA;
                todos.extend(pagina);
                if ultima {
                    break;
                }
            }
            for c in &mut todos {
                c.path = corta(&c.path);
            }
            Some(todos)
        };
        let poner = |n: &mut Self, r, cx: &mut Context<Self>| {
            n.chats = Some(r);
            n.primer_chat(cx);
        };
        self.traer(pedir, poner, cx);
    }
}
