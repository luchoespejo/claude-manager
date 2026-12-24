//! «Saltar a…»: escribir un par de letras y estar ahí. Junta las sesiones, las carpetas donde trabajan, los workspaces y las pantallas de la
//! ventana. No busca archivos ni adentro de las conversaciones.
use std::rc::Rc;

use gpui::{EventEmitter, ScrollHandle};

use super::*;
use crate::{
    campo::{Cambio, Campo},
    derecho::Pedir,
    fecha,
    medida::med,
    piezas::{segmento, sin_nada},
    texto::{coincide, llano},
};

const FILA: f32 = 38.;
const TITULO: f32 = 30.;
const ALTO_LISTA: f32 = 470.; // fijo: la caja no salta de tamaño mientras se escribe
const POCOS: usize = 6; // por grupo mientras no se escribió nada
const CON_NUMERO: usize = 9; // Ctrl+1…9

#[derive(Clone, Copy, PartialEq, Debug)]
enum Clase {
    Sesion,
    Carpeta,
    Workspace,
    Lugar,
}

/// Clase, título de su grupo y cómo se llama en el filtro.
const CLASES: [(Clase, &str, &str); 4] = [
    (Clase::Sesion, "Sesiones", "Sesiones"),
    (Clase::Carpeta, "Carpetas y worktrees", "Carpetas"),
    (Clase::Workspace, "Workspaces", "Workspaces"),
    (Clase::Lugar, "Pantallas", "Pantallas"),
];

enum Marca {
    Icono(&'static str, Hsla),
    Color(Hsla),
}

type Ir = Rc<dyn Fn(&mut Ventana, &mut Window, &mut Context<Ventana>)>;

struct Destino {
    clase: Clase,
    titulo: String,
    detalle: String,
    texto: String, // donde se busca, ya sin tildes
    at: i64,       // último movimiento, en segundos; 0 = nunca
    marca: Marca,
    ir: Ir,
    sesion: Option<String>, // la que abre: con Ctrl+Enter va al lado
}

impl Destino {
    /// Cuanto más arriba en el título, mejor. Lo que solo coincide en la carpeta o la rama va después.
    fn puesto(&self, busca: &str) -> usize {
        let t = llano(&self.titulo);
        match t.find(busca) {
            Some(0) => 0,
            Some(i) if !t[..i].ends_with(char::is_alphanumeric) => 1,
            Some(_) => 2,
            None if coincide(&t, busca) => 3,
            None => 4,
        }
    }
}

struct Grupo {
    titulo: &'static str,
    clase: Clase,
    van: Vec<usize>,
    resto: usize,
}

/// Qué se muestra, en orden. `todos` ya viene por último movimiento.
fn agrupar(todos: &[Destino], solo: Option<Clase>, busca: &str) -> Vec<Grupo> {
    let grupo = |&(clase, titulo, _): &(Clase, &'static str, &str)| {
        let mut van: Vec<usize> = (0..todos.len())
            .filter(|&i| todos[i].clase == clase && coincide(&todos[i].texto, busca))
            .collect();
        let mut resto = 0;
        if !busca.is_empty() {
            van.sort_by_key(|&i| todos[i].puesto(busca)); // estable: a igual puesto, lo más reciente
        } else if solo.is_none() {
            resto = van.len().saturating_sub(POCOS);
            van.truncate(POCOS);
        }
        Grupo {
            titulo: tr!(titulo),
            clase,
            van,
            resto,
        }
    };
    CLASES
        .iter()
        .filter(|c| solo.is_none_or(|s| s == c.0))
        .map(grupo)
        .filter(|g| !g.van.is_empty())
        .collect()
}

pub(super) struct Saltar {
    todos: Vec<Destino>,
    grupos: Vec<Grupo>,
    solo: Option<Clase>,
    buscador: Entity<Campo>,
    sel: usize, // entre lo que se ve
    rollo: ScrollHandle,
}
impl EventEmitter<Pedir> for Saltar {}

impl Saltar {
    /// `desde` es la fila elegida al abrir.
    fn new(todos: Vec<Destino>, desde: usize, cx: &mut Context<Self>) -> Self {
        let buscador = cx.new(|cx| Campo::new(tr!("Una sesión, una carpeta, una rama, una tarjeta…"), cx));
        cx.subscribe(&buscador, |s: &mut Self, _, _: &Cambio, cx| s.rehacer(cx)).detach();
        let grupos = agrupar(&todos, None, "");
        Self {
            todos,
            grupos,
            solo: None,
            buscador,
            sel: desde,
            rollo: ScrollHandle::new(),
        }
    }

    fn rehacer(&mut self, cx: &mut Context<Self>) {
        let busca = llano(self.buscador.read(cx).texto().trim());
        self.grupos = agrupar(&self.todos, self.solo, &busca);
        self.sel = 0;
        self.rollo.set_offset(gpui::Point::default());
        cx.notify();
    }

    fn filtrar(&mut self, solo: Option<Clase>, cx: &mut Context<Self>) {
        self.solo = solo;
        self.rehacer(cx);
    }

    fn a_la_vista(&self) -> impl Iterator<Item = usize> {
        self.grupos.iter().flat_map(|g| g.van.iter().copied())
    }

    fn ir(&self, i: usize, cx: &mut Context<Self>) {
        let ir = self.todos[i].ir.clone();
        cx.emit(Pedir::new(move |v, window, cx| {
            v.cerrar_modal(window, cx);
            ir(v, window, cx);
        }));
    }

    fn cerrar(cx: &mut Context<Self>) {
        cx.emit(Pedir::new(|v, window, cx| v.cerrar_modal(window, cx)));
    }

    fn mover(&mut self, a: usize, cx: &mut Context<Self>) {
        self.sel = a;
        // En la lista también cuentan los títulos de los grupos y los «Ver más» de antes.
        let (mut antes, mut fila) = (0, 0);
        for g in &self.grupos {
            fila += 1;
            if a < antes + g.van.len() {
                fila += a - antes;
                break;
            }
            antes += g.van.len();
            fila += g.van.len() + usize::from(g.resto > 0);
        }
        self.rollo.scroll_to_item(if a == 0 { 0 } else { fila }); // con la primera se ve también su título
        cx.notify();
    }

    fn tecla(&mut self, e: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let (m, n) = (&e.keystroke.modifiers, self.a_la_vista().count());
        match e.keystroke.key.as_str() {
            "escape" => Self::cerrar(cx),
            "enter" => {
                let Some(i) = self.a_la_vista().nth(self.sel) else { return };
                match self.todos[i].sesion.clone().filter(|_| m.control) {
                    Some(id) => cx.emit(Pedir::new(move |v, window, cx| {
                        v.cerrar_modal(window, cx);
                        v.al_lado(&id, window, cx);
                    })),
                    None => self.ir(i, cx),
                }
            }
            "down" if n > 0 => self.mover((self.sel + 1) % n, cx),
            "up" if n > 0 => self.mover((self.sel + n - 1) % n, cx),
            "tab" => {
                // «Todo» es uno más de la vuelta.
                let k = CLASES.len() + 1;
                let i = CLASES.iter().position(|c| Some(c.0) == self.solo).map_or(0, |i| i + 1);
                let va = if m.shift { i + k - 1 } else { i + 1 } % k;
                self.filtrar(va.checked_sub(1).map(|i| CLASES[i].0), cx);
            }
            c if m.control => {
                let Some(x) = c.parse::<usize>().ok().filter(|x| (1..=CON_NUMERO).contains(x)) else {
                    return;
                };
                let sesion = self.a_la_vista().filter(|&i| self.todos[i].clase == Clase::Sesion).nth(x - 1);
                if let Some(i) = sesion {
                    self.ir(i, cx);
                }
            }
            _ => return,
        }
        cx.stop_propagation();
    }

    fn fila(&self, i: usize, puesto: usize, numero: Option<usize>, cx: &Context<Self>) -> AnyElement {
        let d = &self.todos[i];
        let t = cx.global::<Tema>();
        let (elegida, encima) = (puesto == self.sel, t.encima);
        let marca = match d.marca {
            Marca::Icono(n, c) => icono(n, c).size(med(15.)).into_any_element(),
            Marca::Color(c) => div().size(med(10.)).rounded(med(3.)).bg(c).into_any_element(),
        };
        let chico = || div().flex_none().text_size(med(12.)).text_color(t.apagado);
        div()
            .id(i)
            .flex()
            .flex_none()
            .items_center()
            .gap_3()
            .h(med(FILA))
            .mx_2()
            .px_3()
            .rounded_md()
            .cursor_pointer()
            .map(|x| if elegida { x.bg(t.elegido) } else { x.hover(move |x| x.bg(encima)) })
            .child(div().w(med(16.)).flex_none().flex().justify_center().child(marca))
            .child(div().flex_none().max_w(gpui::relative(0.5)).truncate().child(d.titulo.clone()))
            .child(chico().flex_1().min_w_0().truncate().child(d.detalle.clone()))
            .child(chico().child(if d.at > 0 { fecha::hace(d.at) } else { String::new() }))
            .child(chico().w(med(42.)).text_right().children(numero.map(|n| format!("Ctrl+{n}"))))
            .on_click(cx.listener(move |s, _, _, cx| s.ir(i, cx)))
            .into_any_element()
    }

    fn lista(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        let t = cx.global::<Tema>();
        let (mut filas, mut puesto) = (vec![], 0);
        for g in &self.grupos {
            filas.push(
                div()
                    .flex()
                    .flex_none()
                    .items_end()
                    .h(med(TITULO))
                    .px_5()
                    .pb_1()
                    .text_size(med(12.))
                    .text_color(t.apagado)
                    .child(g.titulo)
                    .into_any_element(),
            );
            for (n, &i) in g.van.iter().enumerate() {
                let numero = (g.clase == Clase::Sesion && n < CON_NUMERO).then_some(n + 1);
                filas.push(self.fila(i, puesto, numero, cx));
                puesto += 1;
            }
            if g.resto > 0 {
                let (clase, acento) = (g.clase, t.acento);
                filas.push(
                    div()
                        .id(g.titulo)
                        .flex()
                        .flex_none()
                        .items_center()
                        .h(med(TITULO))
                        .pl(med(48.))
                        .text_size(med(12.))
                        .text_color(t.apagado)
                        .cursor_pointer()
                        .hover(move |d| d.text_color(acento))
                        .child(trf!("Ver {} más", "See {} more", g.resto))
                        .on_click(cx.listener(move |s, _, _, cx| s.filtrar(Some(clase), cx)))
                        .into_any_element(),
                );
            }
        }
        if filas.is_empty() {
            let que = self.buscador.read(cx).texto().trim().to_string();
            let detalle = if que.is_empty() {
                tr!("Todavía no hay nada de esto.").into()
            } else {
                trf!(
                    "No hay nada con «{que}». Probá con el nombre del repo, de la rama o la clave de la tarjeta.",
                    "Nothing matches “{que}”. Try the name of the repo or branch, or the issue key."
                )
            };
            filas.push(sin_nada(tr!("Nada coincide"), detalle, t).into_any_element());
        }
        filas
    }
}

impl Render for Saltar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.global::<Tema>();
        let filtros = [(None, tr!("Todo"))].into_iter().chain(CLASES.map(|c| (Some(c.0), tr!(c.2))));
        let filtros = filtros.map(|(c, n)| segmento(n, n, 0, self.solo == c, t).on_click(cx.listener(move |s, _, _, cx| s.filtrar(c, cx))));
        let arriba = div()
            .flex()
            .flex_none()
            .items_center()
            .gap_3()
            .h(med(52.))
            .px_5()
            .text_size(med(15.))
            .child(icono("buscar", t.apagado).size(med(16.)))
            .child(div().flex_1().min_w_0().child(self.buscador.clone()));
        let clases = div()
            .flex()
            .flex_none()
            .h(med(30.))
            .mx_4()
            .p(med(2.))
            .rounded_lg()
            .border_1()
            .border_color(t.linea)
            .children(filtros);
        let lista = div()
            .id("destinos")
            .h(med(ALTO_LISTA))
            .min_h_0()
            .flex()
            .flex_col()
            .py_1()
            .overflow_y_scroll()
            .track_scroll(&self.rollo)
            .children(self.lista(cx));
        let ayuda = div()
            .flex_none()
            .px_5()
            .py_3()
            .border_t_1()
            .border_color(t.linea)
            .text_size(med(12.))
            .text_color(t.apagado)
            .child(tr!(
                "Flechas: moverse · Enter: ir · Ctrl+Enter: ver al lado · Tab: cambiar el filtro · Esc: cerrar"
            ));
        div()
            .occlude()
            .w(med(720.))
            .max_w(gpui::relative(0.96))
            .max_h_full()
            .flex()
            .flex_col()
            .rounded_xl()
            .overflow_hidden()
            .bg(t.flota)
            .border_1()
            .border_color(t.linea_flota)
            .shadow_lg()
            .text_size(med(13.))
            .on_key_down(cx.listener(Self::tecla))
            .on_mouse_down_out(cx.listener(|_, _, _, cx| Self::cerrar(cx)))
            .child(arriba)
            .child(clases)
            .child(lista)
            .child(ayuda)
    }
}

/// `active_at` viene en milisegundos.
fn movida(s: &Sesion) -> i64 {
    s.active_at / 1000
}

fn cuantas(n: usize) -> String {
    if n == 1 {
        tr!("1 sesión").into()
    } else {
        trf!("{n} sesiones", "{n} sessions")
    }
}

fn unir<'a>(partes: impl IntoIterator<Item = &'a str>) -> String {
    partes.into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" · ")
}

impl Ventana {
    pub(super) fn saltar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let todos = self.destinos(cx);
        // Sin escribir nada, Enter vuelve a la sesión que se miraba antes; si no se ve en la lista, a la primera que no sea la de ahora.
        let ids: Vec<&String> = self.sesiones_por_uso().iter().take(POCOS).map(|s| &s.id).collect();
        let mirando = self.elegida.as_ref().filter(|_| self.centro == Centro::Sesion);
        let anterior = if mirando.is_some() { &self.anterior } else { &self.elegida };
        let desde = ids.iter().position(|i| Some(*i) == anterior.as_ref());
        let desde = desde.or_else(|| ids.iter().position(|i| Some(*i) != mirando)).unwrap_or(0);
        let s = cx.new(|cx| Saltar::new(todos, desde, cx));
        Self::atender(&s, window, cx);
        let foco = s.read(cx).buscador.read(cx).foco.clone();
        self.abrir_modal(s.into(), foco, window, cx);
    }

    fn sesiones_por_uso(&self) -> Vec<&Sesion> {
        let mut v: Vec<&Sesion> = self.estado.sessions.iter().collect();
        v.sort_by_key(|s| std::cmp::Reverse(s.active_at));
        v
    }

    fn destinos(&self, cx: &App) -> Vec<Destino> {
        let t = cx.global::<Tema>();
        let sesiones = self.sesiones_por_uso();
        let a_sesion = |s: &Sesion| -> Ir {
            let id = s.id.clone();
            Rc::new(move |v, window, cx| v.elegir(id.clone(), window, cx))
        };
        let mut todos: Vec<Destino> = sesiones.iter().map(|s| self.destino_sesion(s, a_sesion(s), t)).collect();

        // De cada carpeta, su sesión más reciente: es la que se abre.
        let mut carpetas: Vec<(&Sesion, usize)> = vec![];
        for s in &sesiones {
            match carpetas.iter_mut().find(|c| c.0.cwd == s.cwd) {
                Some(c) => c.1 += 1,
                None => carpetas.push((s, 1)),
            }
        }
        todos.extend(carpetas.into_iter().map(|(s, n)| {
            let g = s.git.clone().unwrap_or_default();
            let ruta = corta(&s.cwd);
            let clase = if g.worktree { "worktree" } else { "" };
            Destino {
                clase: Clase::Carpeta,
                titulo: arbol::ultimo(&s.cwd),
                detalle: unir([g.branch.as_str(), clase, &cuantas(n), &ruta]),
                texto: llano(&[&s.cwd, &g.name, &g.branch].map(String::as_str).join(" ")),
                at: movida(s),
                marca: Marca::Icono(if g.worktree { "worktree" } else { "carpeta" }, t.apagado),
                ir: a_sesion(s),
                sesion: Some(s.id.clone()),
            }
        }));

        todos.extend(self.estado.workspaces.iter().map(|w| {
            let suyas: Vec<&&Sesion> = sesiones.iter().filter(|s| s.workspace == w.id).collect();
            let id = w.id.clone();
            // Sin sesiones no hay qué mostrar: lo que se puede hacer ahí es abrir la primera.
            let ir: Ir = match suyas.first() {
                Some(s) => a_sesion(s),
                None => Rc::new(move |v, window, cx| v.abrir_nueva(Some(id.clone()), window, cx)),
            };
            Destino {
                clase: Clase::Workspace,
                titulo: w.name.clone(),
                detalle: cuantas(suyas.len()),
                texto: llano(&w.name),
                at: suyas.first().map_or(0, |s| movida(s)),
                marca: Marca::Color(color(&w.color, t.acento)),
                ir,
                sesion: suyas.first().map(|s| s.id.clone()),
            }
        }));
        todos.extend(self.pantallas(cx));
        todos
    }

    fn destino_sesion(&self, s: &Sesion, ir: Ir, t: &Tema) -> Destino {
        let g = s.git.clone().unwrap_or_default();
        let ws = self.estado.workspaces.iter().find(|w| w.id == s.workspace).map_or("", |w| &w.name);
        let cuenta = self.cuentas.get(&s.profile).map_or(s.profile.as_str(), |c| c.nombre());
        let tarjeta = s.jira.as_ref().map_or("", |j| &j.key);
        let repo = if g.name.is_empty() { arbol::ultimo(&s.cwd) } else { g.name.clone() };
        let titulo = s.titulo();
        Destino {
            clase: Clase::Sesion,
            detalle: unir([ws, &repo, &g.branch]),
            texto: llano(&[&titulo, &s.cwd, &repo, &g.branch, ws, cuenta, tarjeta].join(" ")),
            titulo,
            at: movida(s),
            marca: Marca::Icono(forma(s), tinta_estado(s, t).unwrap_or(t.apagado)),
            ir,
            sesion: Some(s.id.clone()),
        }
    }

    /// Lo que hoy se abre desde algún lugar de la ventana y conviene poder pedir por su nombre.
    fn pantallas(&self, cx: &App) -> Vec<Destino> {
        let t = cx.global::<Tema>();
        let lugar = |titulo: String, detalle: &str, ic, tinta, ir: Ir| Destino {
            clase: Clase::Lugar,
            texto: llano(&format!("{titulo} {detalle}")),
            titulo,
            detalle: detalle.into(),
            at: 0,
            marca: Marca::Icono(ic, tinta),
            ir,
            sesion: None,
        };
        let mut v = vec![
            lugar(
                tr!("Nueva sesión").into(),
                "Ctrl+Shift+N",
                "mas",
                t.apagado,
                Rc::new(|v, window, cx| v.abrir_nueva(None, window, cx)),
            ),
            lugar(
                "Pull requests".into(),
                "",
                "pr",
                t.apagado,
                Rc::new(|v, window, cx| v.ver_prs(window, cx)),
            ),
        ];
        v.push(lugar(
            tr!("Varias sesiones a la vista").into(),
            "Ctrl+Shift+G",
            "grilla",
            t.apagado,
            Rc::new(|v, window, cx| v.alternar_grilla(window, cx)),
        ));
        v.extend(self.jira.read(cx).cuentas.iter().map(|c| {
            let id = c.id.clone();
            let ir: Ir = Rc::new(move |v, window, cx| v.ver_jira(&id, window, cx));
            lugar(c.name.clone(), "Jira", "tarjeta", color(&c.color, t.apagado), ir)
        }));
        let panel = |p: Panel| -> Ir { Rc::new(move |v, window, cx| v.abrir_panel(p, window, cx)) };
        v.push(lugar(
            tr!("Consumo de las cuentas").into(),
            "",
            "reloj",
            t.apagado,
            panel(Panel::Consumo),
        ));
        v.push(lugar(
            tr!("Memoria de las sesiones").into(),
            "",
            "chip",
            t.apagado,
            panel(Panel::Recursos),
        ));
        v.extend(ajustes::secciones().map(|(s, nombre, ic)| {
            let ir: Ir = Rc::new(move |v, window, cx| v.ver_ajustes_en(s, window, cx));
            lugar(nombre.into(), tr!("Ajustes"), ic, t.apagado, ir)
        }));
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(clase: Clase, titulo: &str, texto: &str) -> Destino {
        Destino {
            clase,
            titulo: titulo.into(),
            detalle: String::new(),
            texto: llano(&format!("{titulo} {texto}")),
            at: 0,
            marca: Marca::Color(gpui::black()),
            ir: Rc::new(|_, _, _| {}),
            sesion: None,
        }
    }

    fn titulos(todos: &[Destino], solo: Option<Clase>, busca: &str) -> Vec<String> {
        let g = agrupar(todos, solo, &llano(busca));
        g.iter().flat_map(|g| &g.van).map(|&i| todos[i].titulo.clone()).collect()
    }

    #[test]
    fn busca_palabras_sueltas_sin_mirar_tildes() {
        let v = [d(Clase::Sesion, "Facturación", "web main"), d(Clase::Sesion, "Otra", "web")];
        assert_eq!(titulos(&v, None, "WEB factúra"), ["Facturación"]);
        assert!(titulos(&v, None, "nada").is_empty());
    }

    #[test]
    fn primero_lo_que_empieza_asi() {
        let v = [
            d(Clase::Sesion, "uno", "api"),
            d(Clase::Sesion, "rapido-api", ""),
            d(Clase::Sesion, "api", ""),
        ];
        assert_eq!(titulos(&v, None, "api"), ["api", "rapido-api", "uno"]);
        let v = [
            d(Clase::Sesion, "api", "fix/web-111-mensaje"),
            d(Clase::Sesion, "WEB-111 · Mensaje de error", ""),
        ];
        assert_eq!(titulos(&v, None, "web-111 mensaje")[0], "WEB-111 · Mensaje de error");
    }

    #[test]
    fn sin_escribir_nada_cada_grupo_muestra_pocos() {
        let v: Vec<_> = (0..10).map(|i| d(Clase::Sesion, &i.to_string(), "")).collect();
        let g = agrupar(&v, None, "");
        assert_eq!((g[0].van.len(), g[0].resto), (POCOS, 4));
        let g = agrupar(&v, Some(Clase::Sesion), "");
        assert_eq!((g[0].van.len(), g[0].resto), (10, 0));
    }
}
