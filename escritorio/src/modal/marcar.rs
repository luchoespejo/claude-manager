//! Tildar varias cosas de una lista que hay que ir a buscar. Se edita una copia y se guarda todo junto.
use std::rc::Rc;

use anyhow::Result;
use gpui::{
    AnyElement, App, AppContext, Context, Entity, EventEmitter, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent, ParentElement,
    Render, SharedString, StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, uniform_list,
};

use super::{AlFallar, Encargo, Listo, Trabajo, marco};
use crate::{
    api::Servidor,
    campo::{Cambio, Campo},
    derecho::Pedir,
    medida::med,
    piezas::{caja, falla, pie, principal, secundario, tilde, vacia},
    tema::Tema,
    texto::{coincide, llano},
    ventana::acercar,
};

const FILA: f32 = 36.;
const FILAS: f32 = 9.; // a la vista; el resto se desplaza

#[derive(Clone)]
pub struct Marca {
    pub valor: String,
    pub texto: String,
    pub detalle: String,
    pub si: bool,
}

type Armar = Rc<dyn Fn(&[Marca]) -> Result<Trabajo, SharedString>>;

pub struct Marcar {
    titulo: SharedString,
    ayuda: &'static str,
    marcas: Option<Result<Vec<Marca>, String>>, // nada mientras se buscan
    pub buscador: Entity<Campo>,
    foco: FocusHandle,
    ocupado: bool,
    error: Option<SharedString>,
    armar: Armar,
    listo: Listo,
}
impl EventEmitter<Pedir> for Marcar {}

impl Marcar {
    pub fn new(
        serv: Servidor,
        titulo: impl Into<SharedString>,
        ayuda: &'static str,
        traer: impl FnOnce(&Servidor) -> Result<Vec<Marca>> + Send + 'static,
        armar: impl Fn(&[Marca]) -> Result<Trabajo, SharedString> + 'static,
        listo: Listo,
        cx: &mut Context<Self>,
    ) -> Self {
        let buscador = cx.new(|cx| Campo::new(tr!("Buscar"), cx));
        cx.subscribe(&buscador, |_, _, _: &Cambio, cx| cx.notify()).detach();
        let t = cx.background_executor().spawn(async move { traer(&serv) });
        cx.spawn(async move |this, cx| {
            let r = t.await.map_err(|e| format!("{e:#}"));
            this.update(cx, |m, cx| {
                m.marcas = Some(r);
                cx.notify();
            })
            .ok();
        })
        .detach();
        Self {
            titulo: titulo.into(),
            ayuda,
            marcas: None,
            buscador,
            foco: cx.focus_handle(),
            ocupado: false,
            error: None,
            armar: Rc::new(armar),
            listo,
        }
    }

    fn todas(&self) -> &[Marca] {
        match &self.marcas {
            Some(Ok(v)) => v,
            _ => &[],
        }
    }

    fn visibles(&self, cx: &App) -> Vec<usize> {
        let q = llano(self.buscador.read(cx).texto());
        let va = |m: &Marca| coincide(&llano(&format!("{} {}", m.valor, m.texto)), &q);
        (0..self.todas().len()).filter(|&i| va(&self.todas()[i])).collect()
    }

    fn poner(&mut self, cuales: &[usize], si: bool, cx: &mut Context<Self>) {
        if let Some(Ok(v)) = &mut self.marcas {
            cuales.iter().for_each(|&i| v[i].si = si);
        }
        self.error = None;
        cx.notify();
    }

    fn guardar(&mut self, cx: &mut Context<Self>) {
        // Sin la lista no se sabe qué quedaría afuera.
        if self.ocupado || !matches!(self.marcas, Some(Ok(_))) {
            return;
        }
        let trabajo = match (self.armar)(self.todas()) {
            Ok(t) => t,
            Err(falta) => {
                self.error = Some(falta);
                return cx.notify();
            }
        };
        (self.ocupado, self.error) = (true, None);
        let este = cx.weak_entity();
        let al_fallar: AlFallar = Rc::new(move |motivo, cx| {
            este.update(cx, |m, cx| {
                (m.ocupado, m.error) = (false, Some(motivo));
                cx.notify();
            })
            .is_ok()
        });
        let (encargo, listo) = (Encargo::new(trabajo), self.listo.clone());
        cx.emit(Pedir::new(move |v, window, cx| {
            if let Some(t) = encargo.tomar() {
                v.trabajar(t, listo.clone(), al_fallar.clone(), window, cx);
            }
        }));
        cx.notify();
    }

    fn tecla(&mut self, e: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        match e.keystroke.key.as_str() {
            "escape" => cx.emit(Pedir::new(|v, window, cx| v.cerrar_modal(window, cx))),
            "enter" => self.guardar(cx),
            _ => return,
        }
        cx.stop_propagation();
    }

    fn fila(&self, i: usize, cx: &mut Context<Self>) -> AnyElement {
        let m = &self.todas()[i];
        let si = m.si;
        let t = cx.global::<Tema>();
        let encima = t.encima;
        div()
            .id(i)
            .w_full()
            .h(med(FILA))
            .px_3()
            .flex()
            .items_center()
            .gap_3()
            .rounded_md()
            .cursor_pointer()
            .hover(move |d| d.bg(encima))
            .child(tilde(si, t))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .when(!si, |d| d.text_color(t.apagado))
                    .child(m.texto.clone()),
            )
            .child(div().flex_none().text_size(med(12.)).text_color(t.apagado).child(m.detalle.clone()))
            .on_click(cx.listener(move |m, _, _, cx| m.poner(&[i], !si, cx)))
            .into_any_element()
    }
}

impl Render for Marcar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let visibles = self.visibles(cx);
        let (total, si) = (self.todas().len(), self.todas().iter().filter(|m| m.si).count());
        let lista = match &self.marcas {
            None => vacia(tr!("Buscando…"), cx.global::<Tema>()),
            Some(Err(e)) => falla(e.clone(), cx.global::<Tema>()).into_any_element(),
            Some(Ok(_)) if visibles.is_empty() => vacia(tr!("Nada coincide"), cx.global::<Tema>()),
            Some(Ok(_)) => {
                let v = visibles.clone();
                let filas =
                    cx.processor(move |m: &mut Self, r: std::ops::Range<usize>, _, cx| r.map(|i| m.fila(v[i], cx)).collect::<Vec<_>>());
                uniform_list("marcas", visibles.len(), filas).size_full().into_any_element()
            }
        };
        let todos_si = !visibles.is_empty() && visibles.iter().all(|&i| self.todas()[i].si);
        let t = cx.global::<Tema>();
        let acento = t.acento;
        let todos = div()
            .id("todos")
            .flex_none()
            .w(med(110.))
            .cursor_pointer()
            .text_color(t.apagado)
            .hover(move |d| d.text_color(acento))
            .child(if todos_si { tr!("Destildar todos") } else { tr!("Tildar todos") })
            .on_click(cx.listener(move |m, _, _, cx| m.poner(&visibles, !todos_si, cx)));
        let cuerpo = div()
            .flex()
            .flex_col()
            .gap_3()
            .pt_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_4()
                    .px_5()
                    .child(caja(&self.buscador, false, window, cx))
                    .child(todos),
            )
            .child(div().h(med(FILA * FILAS)).px_2().pb_2().child(lista));
        let cuenta = div()
            .flex_none()
            .text_size(med(12.))
            .text_color(t.apagado)
            .child(trf!("{si} de {total}", "{si} of {total}"));
        let guardar = principal(
            "guardar",
            if self.ocupado { tr!("Guardando…") } else { tr!("Guardar") },
            self.ocupado,
            t,
        )
        .on_click(cx.listener(|m, _, _, cx| m.guardar(cx)));
        let cancelar = secundario("cancelar", tr!("Cancelar"), t)
            .on_click(cx.listener(|_, _, _, cx| cx.emit(Pedir::new(|v, window, cx| v.cerrar_modal(window, cx)))));
        let botones = div().flex().items_center().gap_3().child(cuenta).child(cancelar).child(guardar);
        let abajo = pie(self.ayuda, self.error.clone(), acercar(t.mal, t), botones, t);
        marco(self.titulo.clone(), 620., cuerpo.into_any_element(), abajo, t)
            .track_focus(&self.foco)
            .on_key_down(cx.listener(Self::tecla))
    }
}
