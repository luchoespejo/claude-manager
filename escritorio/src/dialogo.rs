//! Una pregunta que hay que contestar antes de seguir: confirmar algo que no se deshace o escribir un nombre.
use gpui::{
    AppContext, Context, Entity, EventEmitter, FocusHandle, FontWeight, InteractiveElement, IntoElement, KeyDownEvent, ParentElement,
    Render, SharedString, StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder,
};

use crate::{
    campo::Campo,
    medida::med,
    piezas::{Llave, caja, llave, pie, principal, secundario},
    tema::Tema,
};

pub enum Respuesta {
    Cancelar,
    /// Lo escrito (vacío si no pedía nada) y si quedó prendida la llave.
    Aceptar(String, bool),
}

pub struct Extra {
    pub titulo: &'static str,
    pub detalle: SharedString,
    pub alerta: bool,
}

pub struct Dialogo {
    titulo: SharedString,
    texto: SharedString,
    campo: Option<Entity<Campo>>,
    extra: Option<Extra>,
    si: bool, // cómo está la llave de `extra`
    boton: &'static str,
    peligro: bool,
    foco: FocusHandle,
    foco_extra: FocusHandle,
}
impl EventEmitter<Respuesta> for Dialogo {}

impl Dialogo {
    pub fn confirmar(titulo: impl Into<SharedString>, texto: impl Into<SharedString>, boton: &'static str, cx: &mut Context<Self>) -> Self {
        Self {
            titulo: titulo.into(),
            texto: texto.into(),
            campo: None,
            extra: None,
            si: false,
            boton,
            peligro: true,
            foco: cx.focus_handle(),
            foco_extra: cx.focus_handle().tab_stop(true),
        }
    }

    pub fn pedir(titulo: impl Into<SharedString>, valor: &str, boton: &'static str, cx: &mut Context<Self>) -> Self {
        let campo = cx.new(|cx| {
            let mut c = Campo::new(tr!("Nombre"), cx);
            c.poner(valor.to_string(), cx);
            c.seleccionar_todo();
            c
        });
        Self {
            campo: Some(campo),
            peligro: false,
            ..Self::confirmar(titulo, "", boton, cx)
        }
    }

    /// Para lo que se confirma pero no rompe nada: el botón no va en rojo.
    pub fn tranquilo(self) -> Self {
        Self { peligro: false, ..self }
    }

    pub fn con(self, extra: Extra) -> Self {
        Self {
            extra: Some(extra),
            ..self
        }
    }

    pub fn foco(&self, cx: &gpui::App) -> FocusHandle {
        self.campo.as_ref().map_or(self.foco.clone(), |c| c.read(cx).foco.clone())
    }

    fn aceptar(&mut self, cx: &mut Context<Self>) {
        let texto = self.campo.as_ref().map(|c| c.read(cx).texto().trim().to_string());
        // Un nombre vacío no se guarda: es lo mismo que arrepentirse.
        if texto.as_deref() == Some("") {
            return cx.emit(Respuesta::Cancelar);
        }
        cx.emit(Respuesta::Aceptar(texto.unwrap_or_default(), self.si));
    }

    fn tecla(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        match e.keystroke.key.as_str() {
            "escape" => cx.emit(Respuesta::Cancelar),
            // Sobre la llave, Enter la cambia (lo hace GPUI); no tiene que además aceptar.
            "enter" if !self.foco_extra.is_focused(window) => self.aceptar(cx),
            "tab" if self.extra.is_some() => {
                let va = if self.foco_extra.is_focused(window) {
                    self.foco(cx)
                } else {
                    self.foco_extra.clone()
                };
                window.focus(&va, cx);
            }
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }
}

impl Render for Dialogo {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.global::<Tema>();
        let extra = self.extra.as_ref().map(|x| {
            let l = Llave {
                titulo: x.titulo,
                detalle: x.detalle.clone(),
                si: self.si,
                activa: true,
                color: if x.alerta { t.mal } else { t.acento },
            };
            let cambiar = cx.listener(|d, _, _, cx| {
                d.si = !d.si;
                cx.notify();
            });
            div().px_5().pb_3().child(llave(l, &self.foco_extra, window, t, cambiar))
        });
        let aceptar = principal("aceptar", self.boton, false, t)
            .when(self.peligro, |d| d.bg(t.mal).text_color(crate::tema::tinta_sobre(t.mal)))
            .on_click(cx.listener(|d, _, _, cx| d.aceptar(cx)));
        let cancelar = secundario("cancelar", tr!("Cancelar"), t).on_click(cx.listener(|_, _, _, cx| cx.emit(Respuesta::Cancelar)));
        let botones = div().flex().flex_none().gap_2().child(cancelar).child(aceptar);
        div()
            .track_focus(&self.foco)
            .on_key_down(cx.listener(Self::tecla))
            .w(med(460.))
            .flex()
            .flex_col()
            .rounded_xl()
            .bg(t.flota)
            .border_1()
            .border_color(t.linea_flota)
            .shadow_lg()
            .child(
                div()
                    .px_5()
                    .pt_4()
                    .pb_2()
                    .text_size(med(15.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.titulo.clone()),
            )
            .when(!self.texto.is_empty(), |d| {
                d.child(div().px_5().pb_4().text_color(t.apagado).child(self.texto.clone()))
            })
            .children(
                self.campo
                    .as_ref()
                    .map(|c| div().px_5().pt_1().pb_4().flex().child(caja(c, false, window, cx))),
            )
            .children(extra)
            .child(pie("", None, t.mal, botones, t))
    }
}
