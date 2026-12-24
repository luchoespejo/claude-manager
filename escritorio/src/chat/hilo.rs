//! La conversación: qué filas tiene, cómo se selecciona y a dónde lleva cada clic. El dibujo de cada fila está en `dibujo`.
use std::rc::Rc;

use gpui::{
    Context, FollowMode, InteractiveElement, IntoElement, ListOffset, ListState, MouseButton, MouseDownEvent, ParentElement, Pixels, Point,
    SharedString, StatefulInteractiveElement, Styled, Window, div, list, prelude::FluentBuilder, px,
};

use super::{
    Chat, Conexion, Lectura, Suceso,
    herramienta::{Detalle, detalle, recortar},
    reductor::{Bloque, Mensaje, resumen},
    rollo,
};
use crate::{
    enlaces::{self, Cosa},
    escrito::diferencia,
    escrito::{
        Cual, Leible, Seleccion,
        markdown::{Hoja, Nodo, leer},
        oido,
        texto::Clave,
    },
    medida::med,
    piezas,
    tema::Tema,
    terminal::Toque,
    ventana::cartel,
};

const TURNOS: usize = 12; // los que se ven de entrada; los demás quedan juntos en una línea
const PISTAS: usize = 5;
const RAYAS: usize = 100; // las que entran en el mapa sin pegarse

#[derive(Clone, PartialEq, Debug)]
pub enum Fila {
    Anteriores(usize),
    Plegado(u64, SharedString), // un turno viejo, en una línea
    Plegar(u64),
    Usuario(u64),
    Interno(u64, &'static str),
    Texto(Cual),
    Herramienta(Cual),
    Escribiendo,
    Final(&'static str, bool), // cómo terminó, y si fue un error
}

impl Fila {
    fn cual(&self) -> Option<Cual> {
        match self {
            Fila::Usuario(m) | Fila::Interno(m, _) => Some((*m, 0)),
            Fila::Texto(c) | Fila::Herramienta(c) => Some(*c),
            _ => None,
        }
    }
}

/// Lo que una fila tiene adentro, ya leído. Se guarda porque leer Markdown en cada cuadro sería tirar trabajo.
pub enum Contenido {
    Llano(Rc<Hoja>, bool), // y si quedó recortado
    Nodos(Vec<Nodo>),
    Herramienta(Detalle),
}

impl Contenido {
    fn hojas(&self) -> Vec<&Rc<Hoja>> {
        let mut v = vec![];
        match self {
            Contenido::Llano(h, _) => v.push(h),
            Contenido::Nodos(n) => n.iter().for_each(|n| n.hojas(&mut v)),
            Contenido::Herramienta(d) => v.extend(d.partes.iter().map(|(_, h)| h)),
        }
        v
    }
}

impl Leible for Chat {
    fn seleccion(&mut self) -> &mut Seleccion {
        &mut self.marca
    }
    fn lista(&self) -> &ListState {
        &self.lista
    }
    fn correr(&mut self, cuanto: Pixels) {
        self.quieto();
        self.lista.scroll_by(cuanto);
        if cuanto > px(0.) {
            self.seguir_si_termina();
        }
    }
    fn abrir(&mut self, clave: Clave, cosa: Cosa, donde: Point<Pixels>, cx: &mut Context<Self>) {
        // En el encabezado de una herramienta el clic la despliega.
        if clave.2 > 0 {
            let pistas = self.pistas(clave);
            cx.emit(Suceso::Toque(Toque::Abrir { cosa, pistas, donde }));
        }
    }
}

impl Chat {
    // ---------------------------------------------------------------- filas

    fn armar(&mut self) -> Vec<Fila> {
        let turnos = self.estado.turnos();
        let ocultos = if self.todos { 0 } else { turnos.len().saturating_sub(TURNOS) };
        let mut v = vec![];
        if ocultos > 0 {
            v.push(Fila::Anteriores(ocultos));
        }
        let ultimo = turnos.len().saturating_sub(1);
        for (i, r) in turnos.into_iter().enumerate().skip(ocultos) {
            let mensajes = &self.estado.mensajes[r];
            let turno = mensajes[0].id;
            if i < ultimo {
                if !self.abiertos.contains(&turno) {
                    // Un turno que ya tiene otro después no cambia más: su resumen se arma una vez.
                    let ms = self.estado.duraciones.get(&turno).copied();
                    let texto = self.resumenes.entry(turno).or_insert_with(|| {
                        let primero = &mensajes[0];
                        let dijo = primero.texto().replace('\n', " ");
                        let titulo = match primero.interno() {
                            Some(n) => n.to_string(),
                            None if primero.mio && !dijo.is_empty() => {
                                let corto: String = dijo.chars().take(60).collect();
                                trf!("«{corto}{}»", "“{corto}{}”", if corto.len() < dijo.len() { "…" } else { "" })
                            }
                            None => tr!("Turno anterior").into(),
                        };
                        let hizo = resumen(mensajes, ms);
                        let une = if hizo.is_empty() { "" } else { " · " };
                        format!("{titulo}{une}{hizo}").into()
                    });
                    v.push(Fila::Plegado(turno, texto.clone()));
                    continue;
                }
                v.push(Fila::Plegar(turno));
            }
            for m in mensajes {
                if m.mio {
                    v.push(m.interno().map_or(Fila::Usuario(m.id), |n| Fila::Interno(m.id, n)));
                    continue;
                }
                for (j, b) in m.bloques.iter().enumerate() {
                    match b {
                        Bloque::Texto(t) if !t.trim().is_empty() => v.push(Fila::Texto((m.id, j as u32))),
                        Bloque::Herramienta { .. } => v.push(Fila::Herramienta((m.id, j as u32))),
                        _ => {}
                    }
                }
            }
        }
        if self.trabajando() && self.pedidos.is_empty() {
            v.push(Fila::Escribiendo);
        } else if let Some(r) = self.estado.resultado {
            if self.corte && r.error {
                v.push(Fila::Final(tr!("Cortaste el turno."), false));
            } else if r.cortado {
                v.push(Fila::Final(tr!("Se cortó el turno."), false));
            } else if r.error {
                v.push(Fila::Final(tr!("El turno terminó con error."), true));
            }
        }
        v
    }

    /// Rearma la lista tocando solo lo que cambió: así lo que se está leyendo no se mueve mientras claude escribe.
    pub(super) fn rearmar(&mut self, cx: &mut Context<Self>) {
        let nuevas = self.armar();
        let (r, n) = diferencia(&self.filas, &nuevas);
        if !r.is_empty() || n > 0 {
            self.lista.splice(r, n);
            // Las filas nuevas entran sin alto, y sin él la barra cambia de tamaño al moverse. Las ya medidas no se repiten.
            self.lista = self.lista.clone().measure_all();
        }
        self.filas = nuevas;
        for i in 0..self.filas.len() {
            let Some(c) = self.filas[i].cual() else { continue };
            let antes = self.leido.get(&c).map(|x| x.0);
            if antes.is_some_and(|v| v != self.version(c)) {
                self.leido.remove(&c);
                self.lista.remeasure_items(i..i + 1);
            }
        }
        self.latir(cx);
        cx.notify();
    }

    pub(super) fn bloque(&self, (m, b): Cual) -> Option<&Bloque> {
        // Los mensajes van en orden de número.
        let i = self.estado.mensajes.binary_search_by_key(&m, |m| m.id).ok()?;
        self.estado.mensajes[i].bloques.get(b as usize)
    }

    /// Cambia cuando cambia lo que se ve del bloque.
    fn version(&self, c: Cual) -> u64 {
        let marcas = u64::from(self.desplegadas.contains(&c)) | u64::from(self.enteras.contains(&c)) << 1;
        let largo = match self.bloque(c) {
            Some(Bloque::Texto(t)) => t.len(),
            Some(Bloque::Herramienta { id, entrada, .. }) => entrada.len() * 2 + usize::from(self.estado.salidas.contains_key(id)),
            _ => 0,
        };
        (largo as u64) << 2 | marcas
    }

    pub(super) fn contenido(&mut self, f: &Fila) -> Option<Rc<Contenido>> {
        let c = f.cual()?;
        if let Some((_, x)) = self.leido.get(&c) {
            return Some(x.clone());
        }
        let entera = self.enteras.contains(&c);
        let abierta = self.desplegadas.contains(&c);
        let x = Rc::new(match (self.bloque(c)?, f) {
            (Bloque::Texto(t), Fila::Texto(_)) => Contenido::Nodos(leer(t)),
            (Bloque::Texto(_), Fila::Interno(..)) if !abierta => Contenido::Llano(Hoja::llana(1, "", "\n\n"), false),
            (Bloque::Texto(t), _) => {
                let corto = recortar(t).filter(|_| !entera);
                Contenido::Llano(Hoja::llana(1, corto.unwrap_or(t).to_string(), "\n\n"), corto.is_some())
            }
            (Bloque::Herramienta { id, nombre, entrada }, _) => {
                Contenido::Herramienta(detalle(nombre, entrada, self.estado.salidas.get(id), abierta, entera))
            }
            _ => return None,
        });
        self.leido.insert(c, (self.version(c), x.clone()));
        Some(x)
    }

    pub(super) fn alternar(&mut self, c: Cual, cx: &mut Context<Self>) {
        if !self.desplegadas.remove(&c) {
            self.desplegadas.insert(c);
        }
        self.quieto();
        self.rearmar(cx);
    }

    pub(super) fn ver_todo(&mut self, c: Cual, cx: &mut Context<Self>) {
        self.enteras.insert(c);
        self.quieto();
        self.rearmar(cx);
    }

    /// Abrir algo no tiene que correr lo que se está mirando, ni aunque se esté al final.
    fn quieto(&self) {
        self.lista.set_follow_mode(FollowMode::Normal);
    }

    pub(super) fn turno(&mut self, turno: u64, abrir: bool, cx: &mut Context<Self>) {
        if abrir {
            self.abiertos.insert(turno);
        } else {
            self.abiertos.remove(&turno);
        }
        self.quieto();
        self.rearmar(cx);
    }

    pub(super) fn mostrar_todos(&mut self, cx: &mut Context<Self>) {
        self.todos = true;
        self.quieto();
        self.rearmar(cx);
    }

    // ---------------------------------------------------------------- moverse

    pub(super) fn pagina(&mut self, cuanto: f32, _: &mut Context<Self>) -> bool {
        self.correr(self.lista.viewport_bounds().size.height * cuanto);
        true
    }

    /// Cuánto falta para el final.
    fn al_final(&self) -> Pixels {
        self.lista.max_offset_for_scrollbar().y + self.lista.scroll_px_offset_for_scrollbar().y
    }

    pub(super) fn seguir_si_termina(&self) {
        if self.al_final() < px(2.) {
            self.lista.set_follow_mode(FollowMode::Tail);
        }
    }

    /// Va al mensaje que abre un turno, y lo abre si estaba plegado.
    fn ir_a(&mut self, turno: u64, cx: &mut Context<Self>) {
        self.todos = true;
        self.abiertos.insert(turno);
        self.quieto();
        self.rearmar(cx);
        let este = |f: &Fila| matches!(f, Fila::Plegar(t) | Fila::Usuario(t) if *t == turno);
        if let Some(item_ix) = self.filas.iter().position(este) {
            self.lista.scroll_to(ListOffset {
                item_ix,
                offset_in_item: px(0.),
            });
        }
    }

    // ---------------------------------------------------------------- selección y clics

    /// Los bloques a la vista, con sus hojas. `solo_marcados` evita leer una conversación larga para copiar un renglón.
    fn bloques(&mut self, solo_marcados: bool) -> Vec<(Cual, Vec<Rc<Hoja>>)> {
        let mut v = vec![];
        for f in self.filas.clone() {
            let Some(c) = f.cual().filter(|c| !solo_marcados || self.marca.toca(*c)) else {
                continue;
            };
            if let Some(x) = self.contenido(&f) {
                v.push((c, x.hojas().into_iter().cloned().collect()));
            }
        }
        v
    }

    pub fn copiar(&mut self, cx: &mut Context<Self>) {
        let bloques = self.bloques(true);
        let t = self.marca.copia(&bloques, "\n\n");
        if !t.is_empty() {
            crate::portapapeles::copiar(t, cx);
        }
    }

    pub fn hay_seleccion(&self) -> bool {
        self.marca.hay()
    }

    /// Lo que se puede copiar de donde se hizo el último clic derecho.
    pub fn copiables(&self) -> &[(&'static str, String)] {
        &self.copiables
    }

    pub fn seleccionar_todo(&mut self, cx: &mut Context<Self>) {
        let bloques = self.bloques(false);
        self.marca.todo(&bloques);
        cx.notify();
    }

    fn aprieta(&mut self, e: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.foco(cx), cx);
        self.capa = None;
        self.marca.apretar(e);
        cx.notify();
    }

    fn clic_derecho(&mut self, e: &MouseDownEvent, cx: &mut Context<Self>) {
        let donde = e.position;
        let cosa = self.marca.cosa_en(donde);
        let clave = self.marca.hoja_en(donde);
        self.copiables = clave.map(|c| self.para_copiar(c)).unwrap_or_default();
        let pistas = clave.map(|c| self.pistas(c)).unwrap_or_default();
        cx.emit(Suceso::Toque(Toque::Menu {
            cosa: cosa.map(|x| x.1),
            pistas,
            donde,
        }));
    }

    fn para_copiar(&self, (m, b, n): Clave) -> Vec<(&'static str, String)> {
        let mut v = vec![];
        match self.bloque((m, b)) {
            Some(Bloque::Herramienta { id, nombre, entrada }) => {
                let e: serde_json::Value = serde_json::from_str(entrada).unwrap_or_default();
                let pedido: Vec<String> = match nombre.as_str() {
                    "Bash" => vec![e["command"].as_str().unwrap_or_default().to_string()],
                    _ => super::herramienta::pedido(nombre, &e).into_iter().map(|x| x.1).collect(),
                };
                v.push((
                    if nombre == "Bash" {
                        tr!("Copiar el comando")
                    } else {
                        tr!("Copiar el pedido")
                    },
                    pedido.join("\n"),
                ));
                if let Some(s) = self.estado.salidas.get(id).filter(|s| !s.texto.is_empty()) {
                    v.push((tr!("Copiar la salida entera"), s.texto.clone()));
                }
            }
            Some(Bloque::Texto(t)) => {
                if let Some((_, x)) = self.leido.get(&(m, b))
                    && let Contenido::Nodos(nodos) = &**x
                    && let Some(h) = codigo(nodos, n)
                {
                    v.push((tr!("Copiar el bloque de código"), h.texto.to_string()));
                }
                let i = self.estado.mensajes.binary_search_by_key(&m, |m| m.id);
                v.push((tr!("Copiar el mensaje"), i.map_or(t.clone(), |i| self.estado.mensajes[i].texto())));
            }
            _ => {}
        }
        v
    }

    /// Carpetas nombradas un poco antes, de la más cercana a la más lejana: ahí suele estar lo que claude nombra a secas.
    fn pistas(&self, (m, b, n): Clave) -> Vec<String> {
        let mut salen = vec![];
        let hasta = self.filas.iter().position(|f| f.cual() == Some((m, b))).map_or(0, |i| i + 1);
        for f in self.filas[..hasta].iter().rev().take(6) {
            let Some(c) = f.cual() else { continue };
            let Some((_, x)) = self.leido.get(&c) else { continue };
            for h in x.hojas().into_iter().rev().filter(|h| c != (m, b) || h.n < n) {
                let letras: Vec<char> = h.texto.chars().collect();
                enlaces::carpetas(&letras, &mut salen);
                if salen.len() >= PISTAS {
                    salen.truncate(PISTAS);
                    return salen;
                }
            }
        }
        salen
    }

    // ---------------------------------------------------------------- dibujo

    pub(super) fn hilo(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let oido = oido(self, cx.entity(), window, cx);
        let letra = cx.global::<Lectura>().letra;
        let vacio = self.estado.mensajes.is_empty() && matches!(self.conexion, Conexion::Abierta | Conexion::Inactiva);
        let lejos = self.al_final() > px(400.);
        let t = cx.global::<Tema>();
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .text_size(med(letra))
            .line_height(gpui::relative(1.55))
            .child(oido)
            .child(
                div()
                    .id("hilo")
                    .size_full()
                    .on_mouse_down(MouseButton::Left, cx.listener(Self::aprieta))
                    .on_mouse_down(MouseButton::Right, cx.listener(|c, e, _, cx| c.clic_derecho(e, cx)))
                    .child(
                        list(self.lista.clone(), cx.processor(|c, i, window, cx| c.fila(i, window, cx)))
                            .py_4()
                            .size_full(),
                    ),
            )
            .when(vacio, |d| {
                let texto = tr!("Escribile algo a Claude para empezar. La conversación es la misma que en la terminal.");
                let centro = div().absolute().inset_0().flex().items_center().justify_center().px_6();
                d.child(centro.text_color(t.apagado).child(div().min_w_0().text_center().child(texto)))
            })
            .when(lejos, |d| {
                let boton = piezas::accion_flotante("bajar", "bajar", t.texto, t)
                    .rounded_full()
                    .border_1()
                    .border_color(t.linea_flota)
                    .shadow_md()
                    .tooltip(cartel(tr!("Bajar al final")))
                    .on_click(cx.listener(|c, _, _, cx| {
                        c.lista.set_follow_mode(FollowMode::Tail);
                        cx.notify();
                    }));
                d.child(div().absolute().bottom_3().w_full().flex().justify_center().child(boton))
            })
            .children(self.barra_rollo(cx))
            .children(self.mapa(cx))
    }

    /// Una rayita por cada mensaje de la persona: muestra qué decía y lleva hasta ahí.
    fn mapa(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let turnos = self.estado.turnos();
        let propios: Vec<_> = turnos
            .into_iter()
            .map(|r| &self.estado.mensajes[r])
            .filter(|m| m[0].mio && m[0].interno().is_none())
            .collect();
        if propios.len() < 2 {
            return None;
        }
        // El que se está leyendo: el último que empezó antes del borde de arriba, o el que asoma ahí.
        let arriba = self.lista.logical_scroll_top().item_ix;
        let de = |f: &Fila| match f {
            Fila::Usuario(t) | Fila::Plegado(t, _) | Fila::Plegar(t) => Some(*t),
            _ => None,
        };
        let hasta = (arriba + 1).min(self.filas.len());
        let antes = self.filas[..hasta].iter().rev().find_map(de);
        let actual = match self.al_final() < px(2.) {
            true => propios.last().map(|m| m[0].id), // al final se está leyendo el último, aunque entre todo en la pantalla
            false => antes.or_else(|| self.filas[hasta..].iter().find_map(de)),
        };
        let t = cx.global::<Tema>();
        let (acento, tenue) = (t.acento, t.tenue);
        let plano = |s: String| -> String {
            let s: String = s.chars().take(400).filter(|c| !"*_`#>".contains(*c)).collect();
            s.split_whitespace().collect::<Vec<_>>().join(" ")
        };
        let vista = propios.iter().find(|m| Some(m[0].id) == self.raya).map(|m| {
            let respuesta = m.iter().filter(|x| !x.mio).map(|x| x.texto()).find(|x| !x.is_empty());
            div().absolute().right(med(28.)).top_0().bottom_0().flex().items_center().child(
                div()
                    .w(med(320.))
                    .p_3()
                    .rounded_lg()
                    .bg(t.flota)
                    .border_1()
                    .border_color(t.linea_flota)
                    .shadow_lg()
                    .text_size(med(12.5))
                    .child(div().line_clamp(3).child(plano(m[0].texto())))
                    .children(respuesta.map(|r| div().pt_1().line_clamp(3).text_color(t.apagado).child(plano(r)))),
            )
        });
        // Con cientos de mensajes las rayitas se pegarían en una barra maciza: se muestra una cada tantas, y siempre la actual.
        let cada = propios.len().div_ceil(RAYAS);
        let entra = |(i, m): &(usize, &&[Mensaje])| i % cada == 0 || Some(m[0].id) == actual;
        let rayas = propios.iter().enumerate().filter(entra).map(|(_, m)| {
            let id = m[0].id;
            let color = if Some(id) == actual { acento } else { tenue };
            div()
                .id(("raya", id))
                .flex_1()
                .min_h(med(1.))
                .max_h(med(12.))
                .w_full()
                .flex()
                .items_center()
                .justify_end()
                .cursor_pointer()
                .child(
                    div()
                        .h(med(2.))
                        .rounded_full()
                        .bg(color)
                        .w(med(if Some(id) == actual || Some(id) == self.raya { 16. } else { 10. })),
                )
                .on_hover(cx.listener(move |c, si: &bool, _, cx| {
                    if *si {
                        c.raya = Some(id);
                    } else if c.raya == Some(id) {
                        c.raya = None;
                    }
                    cx.notify();
                }))
                .on_click(cx.listener(move |c, _, _, cx| c.ir_a(id, cx)))
        });
        let tira = div()
            .absolute()
            .right(med(6.))
            .top_6()
            .bottom_6()
            .w(med(18.))
            .flex()
            .flex_col()
            .justify_center()
            .children(rayas);
        Some(
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .right(med(rollo::ANCHO))
                .w(med(24.))
                .child(tira)
                .children(vista),
        )
    }
}

/// El bloque de código que tiene esa hoja, si es que es uno.
fn codigo(nodos: &[Nodo], n: u32) -> Option<&Rc<Hoja>> {
    nodos.iter().find_map(|x| match x {
        Nodo::Codigo(h) => (h.n == n).then_some(h),
        Nodo::Cita(v) => codigo(v, n),
        Nodo::Lista { items, .. } => items.iter().find_map(|i| codigo(&i.nodos, n)),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solo_cambia_el_tramo_distinto() {
        use Fila::*;
        let a = [Usuario(1), Texto((2, 0)), Escribiendo];
        let b = [Usuario(1), Texto((2, 0)), Herramienta((2, 1)), Escribiendo];
        assert_eq!(diferencia(&a, &b), (2..2, 1));
        assert_eq!(diferencia(&b, &b), (4..4, 0));
        assert_eq!(diferencia(&b, &[]), (0..4, 0));
        assert_eq!(diferencia(&[Escribiendo], &[Escribiendo, Escribiendo]), (1..1, 1));
    }
}
