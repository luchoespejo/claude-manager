//! Un formulario que se arma con partes: cada pantalla dice qué pide y qué manda, y acá está una sola vez cómo se ve, cómo se recorre con
//! el teclado y qué pasa mientras se espera la respuesta.
use std::rc::Rc;

use gpui::{
    AnyElement, App, AppContext, Context, Entity, EventEmitter, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent, MouseButton,
    ParentElement, Render, SharedString, StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder,
};

use super::{AlFallar, Encargo, Listo, Trabajo, marco};
use crate::{
    campo::{Cambio, Campo},
    derecho::Pedir,
    eleccion::{self, Eleccion},
    escrito::editor::{self, Editor},
    medida::med,
    piezas::{self, caja, llave, pie, principal, renglon, secundario},
    selector::{Elegido, Opcion, Selector},
    tema::Tema,
    ventana::{acercar, icono},
};

enum Control {
    Campo(Entity<Campo>),
    Largo(Entity<Editor>),
    Selector(Entity<Selector>),
    Eleccion(Entity<Eleccion>),
    Llave {
        detalle: SharedString,
        si: bool,
        alerta: bool,
        foco: FocusHandle,
    },
    Dato(SharedString),
}

struct Parte {
    clave: &'static str,
    rotulo: &'static str,
    control: Control,
}

/// Algo para saber antes de aceptar. Lo grave impide seguir.
struct Nota {
    texto: SharedString,
    grave: bool,
}

type Armar = Rc<dyn Fn(&Formulario, &App) -> Result<Trabajo, SharedString>>;

pub struct Formulario {
    titulo: SharedString,
    texto: SharedString,
    partes: Vec<Parte>,
    notas: Vec<Nota>,
    boton: &'static str,
    ancho: f32,
    ocupado: bool,
    error: Option<SharedString>,
    foco: FocusHandle,
    armar: Armar,
    listo: Listo,
}
impl EventEmitter<Pedir> for Formulario {}

impl Formulario {
    /// `armar` revisa lo escrito y devuelve el pedido, o qué falta. `listo` corre cuando el servidor lo aceptó.
    pub fn new(
        titulo: impl Into<SharedString>,
        boton: &'static str,
        armar: impl Fn(&Self, &App) -> Result<Trabajo, SharedString> + 'static,
        listo: Listo,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            titulo: titulo.into(),
            texto: SharedString::default(),
            partes: vec![],
            notas: vec![],
            boton,
            ancho: 580.,
            ocupado: false,
            error: None,
            foco: cx.focus_handle(),
            armar: Rc::new(armar),
            listo,
        }
    }

    pub fn texto(self, t: impl Into<SharedString>) -> Self {
        Self { texto: t.into(), ..self }
    }

    pub fn nota(mut self, texto: impl Into<SharedString>, grave: bool) -> Self {
        self.notas.push(Nota {
            texto: texto.into(),
            grave,
        });
        self
    }

    fn con(mut self, clave: &'static str, rotulo: &'static str, control: Control) -> Self {
        self.partes.push(Parte { clave, rotulo, control });
        self
    }

    pub fn campo(self, clave: &'static str, rotulo: &'static str, guia: &'static str, valor: &str, cx: &mut Context<Self>) -> Self {
        let c = cx.new(|cx| {
            let mut c = Campo::new(guia, cx);
            c.poner(valor.into(), cx);
            c
        });
        self.con_campo(clave, rotulo, c, cx)
    }

    /// Una clave: se escribe o se pega, pero no se ve.
    pub fn secreto(self, clave: &'static str, rotulo: &'static str, guia: &'static str, cx: &mut Context<Self>) -> Self {
        let c = cx.new(|cx| Campo::new(guia, cx).secreto());
        self.con_campo(clave, rotulo, c, cx)
    }

    fn con_campo(self, clave: &'static str, rotulo: &'static str, c: Entity<Campo>, cx: &mut Context<Self>) -> Self {
        cx.subscribe(&c, |f: &mut Self, _, _: &Cambio, cx| f.cambio(cx)).detach();
        self.con(clave, rotulo, Control::Campo(c))
    }

    pub fn largo(self, clave: &'static str, rotulo: &'static str, guia: &'static str, valor: String, cx: &mut Context<Self>) -> Self {
        let e = cx.new(|cx| {
            let mut e = Editor::new(guia, cx).de_renglones(Some(med(300.)));
            e.cargar(valor, cx);
            e
        });
        cx.subscribe(&e, |f: &mut Self, _, _: &editor::Suceso, cx| f.cambio(cx)).detach();
        self.con(clave, rotulo, Control::Largo(e))
    }

    pub fn selector(self, clave: &'static str, rotulo: &'static str, opciones: Vec<Opcion>, valor: &str, cx: &mut Context<Self>) -> Self {
        let s = cx.new(|cx| Selector::new(opciones, valor, cx));
        cx.subscribe(&s, |f: &mut Self, _, _: &Elegido, cx| f.cambio(cx)).detach();
        self.con(clave, rotulo, Control::Selector(s))
    }

    /// Una lista a la vista, que se va a buscar.
    pub fn eleccion(self, clave: &'static str, rotulo: &'static str, e: Entity<Eleccion>, cx: &mut Context<Self>) -> Self {
        cx.subscribe(&e, |f: &mut Self, _, _: &eleccion::Cambio, cx| f.cambio(cx)).detach();
        self.con(clave, rotulo, Control::Eleccion(e))
    }

    pub fn llave(
        self,
        clave: &'static str,
        titulo: &'static str,
        detalle: impl Into<SharedString>,
        si: bool,
        cx: &mut Context<Self>,
    ) -> Self {
        let control = Control::Llave {
            detalle: detalle.into(),
            si,
            alerta: false,
            foco: cx.focus_handle().tab_stop(true),
        };
        self.con(clave, titulo, control)
    }

    pub fn dato(self, rotulo: &'static str, valor: impl Into<SharedString>) -> Self {
        self.con("", rotulo, Control::Dato(valor.into()))
    }

    /// Lo que hay en una parte, sin espacios de más. De una llave, «1» si está prendida.
    pub fn valor(&self, clave: &str, cx: &App) -> String {
        let p = self.partes.iter().find(|p| p.clave == clave);
        match p.map(|p| &p.control) {
            Some(Control::Campo(c)) => c.read(cx).texto().trim().into(),
            Some(Control::Largo(e)) => e.read(cx).texto().trim().into(),
            Some(Control::Selector(s)) => s.read(cx).valor().into(),
            Some(Control::Eleccion(e)) => e.read(cx).elegida().map_or(String::new(), |o| o.valor.clone()),
            Some(Control::Llave { si: true, .. }) => "1".into(),
            _ => String::new(),
        }
    }

    fn cambio(&mut self, cx: &mut Context<Self>) {
        self.error = None;
        cx.notify();
    }

    fn focos(&self, cx: &App) -> Vec<FocusHandle> {
        let uno = |p: &Parte| match &p.control {
            Control::Campo(c) => Some(c.read(cx).foco.clone()),
            Control::Largo(e) => Some(e.read(cx).foco.clone()),
            Control::Selector(s) => Some(s.read(cx).foco.clone()),
            Control::Eleccion(e) => Some(e.read(cx).foco(cx)),
            Control::Llave { foco, .. } => Some(foco.clone()),
            Control::Dato(_) => None,
        };
        self.partes.iter().filter_map(uno).collect()
    }

    /// Lo primero que se puede escribir.
    pub fn foco(&self, cx: &App) -> FocusHandle {
        self.focos(cx).into_iter().next().unwrap_or(self.foco.clone())
    }

    fn bloqueado(&self) -> bool {
        self.notas.iter().any(|n| n.grave)
    }

    fn enviar(&mut self, cx: &mut Context<Self>) {
        if self.ocupado || self.bloqueado() {
            return;
        }
        let armar = self.armar.clone();
        match armar(self, cx) {
            Err(falta) => self.error = Some(falta),
            Ok(trabajo) => {
                (self.ocupado, self.error) = (true, None);
                let este = cx.weak_entity();
                let al_fallar: AlFallar = Rc::new(move |motivo, cx| {
                    este.update(cx, |f, cx| {
                        (f.ocupado, f.error) = (false, Some(motivo));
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
            }
        }
        cx.notify();
    }

    fn tecla(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let m = &e.keystroke.modifiers;
        match e.keystroke.key.as_str() {
            "escape" => cx.emit(Pedir::new(|v, window, cx| v.cerrar_modal(window, cx))),
            "tab" => {
                let f = self.focos(cx);
                if !f.is_empty() {
                    let n = f.len();
                    let va = match f.iter().position(|x| x.is_focused(window)) {
                        Some(i) if m.shift => (i + n - 1) % n,
                        Some(i) => (i + 1) % n,
                        None => 0,
                    };
                    window.focus(&f[va], cx);
                }
            }
            // En una caja de varios renglones Enter baja; para mandar desde ahí, Ctrl+Enter.
            "enter" if m.control || !self.en_llave(window) => self.enviar(cx),
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    fn en_llave(&self, window: &Window) -> bool {
        let es = |p: &Parte| matches!(&p.control, Control::Llave { foco, .. } if foco.is_focused(window));
        self.partes.iter().any(es)
    }

    fn dibujar(&self, i: usize, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let p = &self.partes[i];
        let t = cx.global::<Tema>();
        match &p.control {
            Control::Campo(c) => renglon(p.rotulo, caja(c, false, window, cx), true, t).into_any_element(),
            Control::Selector(s) => renglon(p.rotulo, s.clone(), true, t).into_any_element(),
            Control::Dato(d) => renglon(p.rotulo, div().min_w_0().truncate().child(d.clone()), true, t).into_any_element(),
            Control::Eleccion(e) => div()
                .flex()
                .flex_col()
                .flex_none()
                .gap_2()
                .py_2()
                .child(div().text_color(t.apagado).child(p.rotulo))
                .child(e.clone())
                .into_any_element(),
            Control::Largo(e) => {
                let borde = if e.read(cx).foco.is_focused(window) { t.acento } else { t.linea };
                div()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .gap_2()
                    .py_2()
                    .when(!p.rotulo.is_empty(), |d| d.child(div().text_color(t.apagado).child(p.rotulo)))
                    .child(
                        div()
                            .min_h(med(120.))
                            .px_3()
                            .py_2()
                            .rounded_md()
                            .border_1()
                            .border_color(borde)
                            // Un clic en el hueco de la caja también es para escribir.
                            .on_mouse_down(MouseButton::Left, {
                                let foco = e.read(cx).foco.clone();
                                move |_, window, cx| window.focus(&foco, cx)
                            })
                            .child(e.clone()),
                    )
                    .into_any_element()
            }
            Control::Llave { detalle, si, alerta, foco } => {
                let l = piezas::Llave {
                    titulo: p.rotulo,
                    detalle: detalle.clone(),
                    si: *si,
                    activa: true,
                    color: if *alerta { t.mal } else { t.acento },
                };
                let cambiar = cx.listener(move |f, _, _, cx| {
                    if let Control::Llave { si, .. } = &mut f.partes[i].control {
                        *si = !*si;
                    }
                    f.cambio(cx);
                });
                llave(l, foco, window, t, cambiar).into_any_element()
            }
        }
    }
}

impl Render for Formulario {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let partes: Vec<AnyElement> = (0..self.partes.len()).map(|i| self.dibujar(i, window, cx)).collect();
        let t = cx.global::<Tema>();
        let notas = self.notas.iter().map(|n| {
            let c = if n.grave { t.mal } else { t.aviso };
            div()
                .flex()
                .flex_none()
                .items_start()
                .gap_2()
                .py_1()
                .text_color(acercar(c, t))
                .child(icono("alerta", c).size(med(15.)).mt(med(2.)))
                .child(div().flex_1().min_w_0().child(n.texto.clone()))
        });
        let cuerpo = div()
            .id("formulario")
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .px_5()
            .pb_3()
            .when(!self.texto.is_empty(), |d| {
                d.child(div().flex_none().pb_2().text_color(t.apagado).child(self.texto.clone()))
            })
            .children(notas)
            .children(partes);
        let bloqueado = self.bloqueado();
        let aceptar = principal(
            "aceptar",
            if self.ocupado { tr!("Un momento…") } else { self.boton },
            self.ocupado || bloqueado,
            t,
        )
        .w_auto()
        .min_w(med(140.))
        .px_4()
        .when(bloqueado, |d| d.cursor_not_allowed())
        .on_click(cx.listener(|f, _, _, cx| f.enviar(cx)));
        let cancelar = secundario("cancelar", tr!("Cancelar"), t)
            .on_click(cx.listener(|_, _, _, cx| cx.emit(Pedir::new(|v, window, cx| v.cerrar_modal(window, cx)))));
        let botones = div().flex().flex_none().gap_2().child(cancelar).child(aceptar);
        let abajo = pie("", self.error.clone(), acercar(t.mal, t), botones, t);
        marco(self.titulo.clone(), self.ancho, cuerpo.into_any_element(), abajo, t)
            .track_focus(&self.foco)
            .on_key_down(cx.listener(Self::tecla))
    }
}
