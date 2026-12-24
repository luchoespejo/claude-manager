//! Elegir la tarjeta de una sesión: la que nombra su título, las propias sin terminar o la que se busque.
use std::time::Duration;

use gpui::{
    AnyElement, AppContext, Context, Entity, EventEmitter, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent, ParentElement,
    Render, ScrollHandle, SharedString, StatefulInteractiveElement, Styled, Task, Window, div,
};

use super::{Cuenta, Tarjeta, Tarjetas, clave_en};
use crate::{
    api::{Servidor, Sesion},
    campo::{Cambio, Campo},
    derecho::Pedir,
    medida::med,
    modal::marco,
    piezas::{caja, falla, fila_con, pie, secundario, vacia},
    tema::{Tema, color},
    ventana::icono,
};

const TOPE: usize = 30;

/// Una para elegir y de qué cuenta es.
type Opcion = (Cuenta, Tarjeta);

pub struct Vincular {
    serv: Servidor,
    sesion: String,
    titulo: String,
    vigente: Option<(String, String)>, // cuenta y clave de la que ya tiene
    cuentas: Vec<Cuenta>,
    buscador: Entity<Campo>,
    opciones: Option<Vec<Opcion>>,
    error: String,
    marcada: usize,
    rollo: ScrollHandle,
    carga: Option<Task<()>>,
}
impl EventEmitter<Pedir> for Vincular {}

/// Las cuentas del workspace. Si nadie las repartió, todas.
fn de_aca(cuentas: &[Cuenta], workspace: &str) -> Vec<Cuenta> {
    let suyas: Vec<Cuenta> = cuentas
        .iter()
        .filter(|c| c.workspaces.iter().any(|w| w == workspace))
        .cloned()
        .collect();
    if suyas.is_empty() { cuentas.to_vec() } else { suyas }
}

/// La que nombra el título va primera. La que la sesión ya tiene no se ofrece.
fn ordenar(mut v: Vec<Opcion>, nombrada: Option<&str>, vigente: Option<&(String, String)>) -> Vec<Opcion> {
    v.retain(|(c, x)| vigente.is_none_or(|(cuenta, clave)| *cuenta != c.id || *clave != x.key));
    v.sort_by_key(|(_, x)| nombrada != Some(x.key.as_str())); // el orden es estable: el resto queda como vino
    v.truncate(TOPE);
    v
}

/// Lo que ofrecen las cuentas, y el último error. Sin texto, las asignadas a uno; con texto, cualquiera que siga abierta.
fn traer(s: &Servidor, cuentas: Vec<Cuenta>, texto: &str, nombrada: Option<&str>) -> (Vec<Opcion>, String) {
    let (mut v, mut error): (Vec<Opcion>, String) = (vec![], String::new());
    for c in cuentas {
        let ruta = format!("/api/jira/accounts/{}", c.id);
        let buscar = |q: &str| s.leer_con::<Tarjetas>(&format!("{ruta}/search"), &[("preset", "all"), ("q", q)]);
        let r = if texto.is_empty() {
            s.leer::<Tarjetas>(&format!("{ruta}/issues"))
        } else {
            buscar(texto)
        };
        match r {
            Ok(d) => {
                if !d.error.is_empty() {
                    error = format!("{}: {}", c.name, d.error);
                }
                v.extend(d.issues.into_iter().filter(|x| x.category != "done").map(|x| (c.clone(), x)));
            }
            Err(e) => error = format!("{}: {e:#}", c.name),
        }
        // La que nombra el título puede ser de otra persona: entre las propias no aparece.
        if let Some(k) = nombrada.filter(|k| !v.iter().any(|(_, x)| x.key == *k))
            && let Ok(d) = buscar(k)
        {
            v.extend(d.issues.into_iter().filter(|x| x.key == k).map(|x| (c.clone(), x)));
        }
    }
    (v, error)
}

impl Vincular {
    pub fn new(serv: Servidor, s: &Sesion, cuentas: &[Cuenta], cx: &mut Context<Self>) -> Self {
        let buscador = cx.new(|cx| Campo::new(tr!("Buscar por texto, clave o número"), cx));
        cx.subscribe(&buscador, |x: &mut Self, _, _: &Cambio, cx| x.buscar(cx)).detach();
        let mut x = Self {
            serv,
            sesion: s.id.clone(),
            titulo: s.titulo(),
            vigente: s.jira.as_ref().map(|j| (j.account.clone(), j.key.clone())),
            cuentas: de_aca(cuentas, &s.workspace),
            buscador,
            opciones: None,
            error: String::new(),
            marcada: 0,
            rollo: ScrollHandle::new(),
            carga: None,
        };
        x.buscar(cx);
        x
    }

    pub fn foco(&self, cx: &gpui::App) -> FocusHandle {
        self.buscador.read(cx).foco.clone()
    }

    fn buscar(&mut self, cx: &mut Context<Self>) {
        let texto = self.buscador.read(cx).texto().trim().to_string();
        let nombrada = clave_en(&self.titulo).filter(|_| texto.is_empty());
        let (s, cuentas, reloj) = (self.serv.clone(), self.cuentas.clone(), cx.background_executor().clone());
        let vigente = self.vigente.clone();
        let t = cx.background_executor().spawn(async move {
            if !texto.is_empty() {
                reloj.timer(Duration::from_millis(350)).await; // que no salga un pedido por letra
            }
            let (v, error) = traer(&s, cuentas, &texto, nombrada.as_deref());
            (ordenar(v, nombrada.as_deref(), vigente.as_ref()), error)
        });
        // Reemplazar la anterior la descarta: una respuesta vieja no pisa a la última búsqueda.
        self.carga = Some(cx.spawn(async move |this, cx| {
            let (v, error) = t.await;
            this.update(cx, |x, cx| {
                (x.opciones, x.error, x.carga, x.marcada) = (Some(v), error, None, 0);
                x.rollo.scroll_to_item(0);
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    fn mover(&mut self, paso: isize, cx: &mut Context<Self>) {
        let n = self.opciones.as_ref().map_or(0, Vec::len);
        if n > 0 {
            self.marcada = (self.marcada as isize + paso).rem_euclid(n as isize) as usize;
            self.rollo.scroll_to_item(self.marcada);
            cx.notify();
        }
    }

    fn elegir(&mut self, i: usize, cx: &mut Context<Self>) {
        // Mientras se busca, lo que se ve es de la búsqueda anterior: Enter vincularía otra.
        if self.carga.is_some() {
            return;
        }
        let Some((c, x)) = self.opciones.as_ref().and_then(|v| v.get(i)) else {
            return;
        };
        let (sesion, a) = (self.sesion.clone(), (c.id.clone(), x.key.clone()));
        cx.emit(Pedir::new(move |v, window, cx| {
            v.vincular(&sesion, Some(a.clone()), cx);
            v.cerrar_modal(window, cx);
        }));
    }

    fn tecla(&mut self, e: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        match e.keystroke.key.as_str() {
            "escape" => cx.emit(Pedir::new(|v, window, cx| v.cerrar_modal(window, cx))),
            "enter" => self.elegir(self.marcada, cx),
            "down" => self.mover(1, cx),
            "up" => self.mover(-1, cx),
            _ => return,
        }
        cx.stop_propagation();
    }

    fn opcion(&self, i: usize, (c, x): &Opcion, cx: &Context<Self>) -> AnyElement {
        let t = cx.global::<Tema>();
        let mut detalle = format!("{} · {}", x.key, x.status);
        if self.cuentas.len() > 1 {
            detalle = format!("{detalle} · {}", c.name);
        }
        let marca = icono("tarjeta", color(&c.color, t.apagado)).size(med(15.));
        fila_con(("opcion", i), marca, x.summary.clone(), detalle, i == self.marcada, t)
            .on_click(cx.listener(move |x, _, _, cx| x.elegir(i, cx)))
            .into_any_element()
    }
}

impl Render for Vincular {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.global::<Tema>();
        let buscando = !self.buscador.read(cx).texto().trim().is_empty();
        let nada = match (&self.opciones, buscando) {
            (None, _) => Some(tr!("Buscando tarjetas…")),
            (Some(v), true) if v.is_empty() => Some(tr!("Ninguna tarjeta abierta coincide.")),
            (Some(v), false) if v.is_empty() => Some(tr!("No tenés tarjetas sin terminar. Buscá otra por texto o por clave.")),
            _ => None,
        };
        let filas: Vec<AnyElement> = self
            .opciones
            .iter()
            .flatten()
            .enumerate()
            .map(|(i, o)| self.opcion(i, o, cx))
            .collect();
        let lista = div()
            .id("tarjetas")
            .h(med(380.))
            .overflow_y_scroll()
            .track_scroll(&self.rollo)
            .flex()
            .flex_col()
            .px_2()
            .pb_2()
            .children(nada.filter(|_| self.error.is_empty()).map(|n| vacia(n, t)))
            .children(filas);
        let cuerpo = div()
            .flex()
            .flex_col()
            .gap_3()
            .pt_1()
            .child(div().flex().px_5().child(caja(&self.buscador, false, window, cx)))
            .children((!self.error.is_empty()).then(|| falla(self.error.clone(), t)))
            .child(lista);
        let cancelar = secundario("cancelar", tr!("Cancelar"), t)
            .on_click(cx.listener(|_, _, _, cx| cx.emit(Pedir::new(|v, window, cx| v.cerrar_modal(window, cx)))));
        let ayuda = match &self.vigente {
            Some(_) => tr!("Reemplaza a la que tiene ahora."),
            None => tr!("Queda a la vista en la cabecera de la sesión."),
        };
        let titulo: SharedString = trf!("Tarjeta para «{}»", "Issue for “{}”", self.titulo).into();
        marco(titulo, 620., cuerpo.into_any_element(), pie(ayuda, None, t.mal, cancelar, t), t).on_key_down(cx.listener(Self::tecla))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opcion(cuenta: &str, clave: &str) -> Opcion {
        let c = Cuenta {
            id: cuenta.into(),
            ..Default::default()
        };
        let x = Tarjeta {
            key: clave.into(),
            ..Default::default()
        };
        (c, x)
    }

    #[test]
    fn la_nombrada_va_primera_y_la_vigente_no_se_ofrece() {
        let v = vec![
            opcion("a", "WEB-1"),
            opcion("a", "WEB-2"),
            opcion("a", "WEB-3"),
            opcion("b", "WEB-1"),
        ];
        let v = ordenar(v, Some("WEB-3"), Some(&("a".into(), "WEB-1".into())));
        let claves: Vec<_> = v.iter().map(|(c, x)| (c.id.as_str(), x.key.as_str())).collect();
        assert_eq!(claves, [("a", "WEB-3"), ("a", "WEB-2"), ("b", "WEB-1")]);
    }

    #[test]
    fn sin_repartir_se_buscan_todas_las_cuentas() {
        let c = |id: &str, w: &[&str]| Cuenta {
            id: id.into(),
            workspaces: w.iter().map(|x| x.to_string()).collect(),
            ..Default::default()
        };
        let v = [c("a", &["uno"]), c("b", &[])];
        assert_eq!(de_aca(&v, "uno").len(), 1);
        assert_eq!(de_aca(&v, "otro").len(), 2);
    }
}
