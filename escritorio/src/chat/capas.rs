//! Lo que se despliega desde el pie de la caja: permisos, modelo y esfuerzo, uso del contexto y cómo se lee. Se maneja con el mouse o
//! con flechas, Enter y Esc, sin sacarle el foco a lo que se está escribiendo.
use std::time::Duration;

use gpui::{
    Anchor, AnyElement, App, Context, Div, Entity, Hsla, InteractiveElement, IntoElement, MouseButton, ParentElement, PathBuilder, Pixels,
    SharedString, StatefulInteractiveElement, Styled, Window, anchored, canvas, deferred, div, point, prelude::FluentBuilder, px,
};
use serde::Deserialize;
use serde_json::json;

use super::{Chat, Lectura, Suceso};
use crate::{
    deslizador::{Deslizador, Parada},
    medida::{med, zoom},
    modelos::nombre_nivel,
    piezas,
    tema::Tema,
    ventana::{cartel, icono},
};

const LETRAS: std::ops::RangeInclusive<u32> = 11..=22;

#[derive(Clone, Copy, PartialEq)]
pub enum Capa {
    Permisos,
    Modelo,
    Contexto,
    Lectura,
}

/// El desglose de /context.
#[derive(Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Contexto {
    categories: Vec<Categoria>,
    total_tokens: u64,
    max_tokens: u64,
}

#[derive(Clone, Default, Deserialize)]
#[serde(default)]
struct Categoria {
    name: String,
    tokens: u64,
    kind: String,
}

pub struct Modo {
    valor: &'static str,
    pub nombre: &'static str,
    detalle: &'static str,
    pub icono: &'static str,
    pub peligro: bool,
}

const MODOS: [Modo; 4] = [
    Modo {
        valor: "default",
        nombre: "Pedir aprobación",
        detalle: "Claude pregunta antes de editar o correr comandos.",
        icono: "mano",
        peligro: false,
    },
    Modo {
        valor: "acceptEdits",
        nombre: "Aceptar ediciones",
        detalle: "Edita archivos de la carpeta sin preguntar; los comandos sí preguntan.",
        icono: "lapiz",
        peligro: false,
    },
    Modo {
        valor: "auto",
        nombre: "Aprobar por mí",
        detalle: "Un clasificador aprueba lo seguro y frena lo riesgoso.",
        icono: "escudo-si",
        peligro: false,
    },
    Modo {
        valor: "bypassPermissions",
        nombre: "Acceso total",
        detalle: "No pregunta nada: edita, borra y ejecuta. Solo en carpetas de confianza.",
        icono: "escudo",
        peligro: true,
    },
];

fn categoria(n: &str) -> &str {
    match n {
        "System prompt" => tr!("Prompt de sistema"),
        "System tools" => tr!("Herramientas"),
        "MCP server instructions" => tr!("Instrucciones de MCP"),
        "MCP tools" | "MCP tools (deferred)" => tr!("Herramientas MCP"),
        "Custom agents" => tr!("Agentes"),
        "Memory files" => tr!("Memoria (CLAUDE.md)"),
        "Messages" => tr!("Mensajes"),
        "Autocompact buffer" => tr!("Reserva para compactar"),
        "Free space" => tr!("Libre"),
        "System tools (deferred)" => tr!("Herramientas del sistema"),
        otro => otro,
    }
}

/// 1234567 → 1,2M; 45600 → 45,6k.
fn miles(n: u64) -> String {
    let con = |v: f64, letra: &str| format!("{}{letra}", crate::idioma::decimal(v, usize::from((v * 10.).round() % 10. != 0.)));
    match n {
        1_000_000.. => con(n as f64 / 1e6, "M"),
        1000.. => con(n as f64 / 1e3, "k"),
        _ => n.to_string(),
    }
}

/// El deslizador del tamaño de letra, puesto en el que vale ahora.
pub fn poner_letra(d: &Entity<Deslizador>, cx: &mut App) {
    let ahora = cx.global::<Lectura>().letra.to_string();
    let una = |n: u32| Parada {
        valor: n.to_string(),
        texto: n.to_string().into(),
    };
    d.update(cx, |d, cx| {
        if d.valor() != ahora {
            d.poner(LETRAS.map(una).collect(), &ahora, cx);
        }
    });
}

impl Chat {
    // ---------------------------------------------------------------- qué hace cada una

    pub(super) fn abrir_capa(&mut self, c: Capa, cx: &mut Context<Self>) {
        self.capa = Some(c);
        self.marcada = match c {
            Capa::Permisos => MODOS.iter().position(|m| m.valor == self.modo().valor).unwrap_or(0),
            Capa::Modelo => self
                .catalogo
                .opciones()
                .iter()
                .position(|o| o.valor == self.sesion.model)
                .unwrap_or(0),
            _ => 0,
        };
        if c == Capa::Contexto {
            self.pedir_contexto(cx);
        }
        cx.notify();
    }

    pub(super) fn tecla_capa(&mut self, k: &str, _: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(c) = self.capa else { return false };
        let n = match c {
            Capa::Permisos => MODOS.len(),
            Capa::Modelo => self.catalogo.opciones().len(),
            _ => 0,
        };
        match k {
            "up" if n > 0 => self.marcada = (self.marcada + n - 1) % n,
            "down" if n > 0 => self.marcada = (self.marcada + 1) % n,
            "enter" if n > 0 => self.elegir_marcada(cx),
            "escape" | "enter" => self.capa = None,
            "left" | "right" => {
                let d = match c {
                    Capa::Modelo if !self.trabajando() => &self.esfuerzo,
                    Capa::Lectura => &self.letra,
                    _ => return true,
                };
                d.clone().update(cx, |d, cx| d.correr(k == "right", cx));
            }
            _ => return false,
        }
        true
    }

    fn elegir_marcada(&mut self, cx: &mut Context<Self>) {
        let i = self.marcada;
        match self.capa {
            Some(Capa::Permisos) => {
                self.capa = None;
                if let Some(m) = MODOS.get(i).filter(|m| m.valor != self.modo().valor) {
                    let antes = std::mem::replace(&mut self.sesion.perm_mode, m.valor.into());
                    self.ajustar(json!({"permMode": m.valor}), move |c| c.sesion.perm_mode = antes, cx);
                }
            }
            Some(Capa::Modelo) if !self.trabajando() => {
                let Some(m) = self.catalogo.opciones().get(i).map(|o| o.valor.clone()) else {
                    return;
                };
                if m != self.sesion.model {
                    let antes = std::mem::replace(&mut self.sesion.model, m.clone());
                    self.ajustar(json!({"model": m}), move |c| c.sesion.model = antes, cx);
                    self.poner_esfuerzos(cx);
                }
            }
            _ => {}
        }
    }

    /// Lo elegido se ve al instante; si el servidor no lo acepta, vuelve a lo que era.
    fn ajustar(&mut self, cuerpo: serde_json::Value, volver: impl FnOnce(&mut Self) + 'static, cx: &mut Context<Self>) {
        let (s, ruta) = (self.serv.clone(), self.ruta("convo/settings"));
        let t = cx.background_executor().spawn(async move { s.enviar("POST", &ruta, cuerpo) });
        cx.spawn(async move |this, cx| {
            if let Err(e) = t.await {
                this.update(cx, |c, cx| {
                    volver(c);
                    c.nota = None;
                    c.poner_esfuerzos(cx);
                    c.fallo(trf!("No se pudo cambiar: {e:#}", "Couldn't change it: {e:#}"), cx);
                })
                .ok();
            }
        })
        .detach();
        cx.notify();
    }

    pub(super) fn leer_catalogo(&mut self, cx: &mut Context<Self>) {
        let (s, cuenta) = (self.serv.clone(), self.sesion.profile.clone());
        let t = cx
            .background_executor()
            .spawn(async move { s.leer(&format!("/api/profiles/{cuenta}/models")) });
        cx.spawn(async move |this, cx| {
            if let Ok(c) = t.await {
                this.update(cx, |x, cx| {
                    x.catalogo = c;
                    x.poner_esfuerzos(cx);
                })
                .ok();
            }
        })
        .detach();
        self.poner_esfuerzos(cx);
    }

    pub(super) fn poner_esfuerzos(&mut self, cx: &mut Context<Self>) {
        let (paradas, valor) = (self.catalogo.esfuerzos(&self.sesion.model).paradas, self.sesion.effort.clone());
        self.esfuerzo.update(cx, |d, cx| d.poner(paradas, &valor, cx));
    }

    /// Cambiar el esfuerzo reinicia a claude: se espera a que la persona suelte el deslizador en lugar de hacerlo en cada parada.
    pub(super) fn cambio_esfuerzo(&mut self, cx: &mut Context<Self>) {
        let nuevo = self.esfuerzo.read(cx).valor().to_string();
        if nuevo == self.sesion.effort || !self.catalogo.esfuerzos(&self.sesion.model).regulable {
            self.aplica = None;
            return cx.notify();
        }
        self.aplica = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(600)).await;
            this.update(cx, |c, cx| {
                let antes = std::mem::replace(&mut c.sesion.effort, nuevo.clone());
                let aviso = tr!("El esfuerzo nuevo se aplica desde el próximo mensaje: Claude arranca de nuevo con la misma conversación.");
                c.nota = Some(aviso.into());
                c.ajustar(json!({"effort": nuevo}), move |c| c.sesion.effort = antes, cx);
            })
            .ok();
        }));
        cx.notify();
    }

    pub(super) fn cambio_letra(&mut self, cx: &mut Context<Self>) {
        let l = *cx.global::<Lectura>();
        if let Ok(letra) = self.letra.read(cx).valor().parse()
            && letra != l.letra
        {
            cx.emit(Suceso::Lectura(Lectura { letra, ..l }));
        }
    }

    /// Ctrl +, − y 0. El 0 vuelve al tamaño de fábrica.
    pub(super) fn agrandar(&mut self, cuanto: f32, cx: &mut Context<Self>) -> bool {
        let l = *cx.global::<Lectura>();
        let letra = if cuanto == 0. { Lectura::LETRA } else { l.letra + cuanto };
        cx.emit(Suceso::Lectura(Lectura::new(letra, l.ancho)));
        true
    }

    pub(super) fn pedir_contexto(&mut self, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.pide_contexto, true) {
            return;
        }
        let (s, ruta) = (self.serv.clone(), self.ruta("convo/context"));
        let t = cx.background_executor().spawn(async move { s.leer::<Contexto>(&ruta) });
        cx.spawn(async move |this, cx| {
            let r = t.await;
            this.update(cx, |c, cx| {
                c.pide_contexto = false;
                c.sin_contexto = r.as_ref().err().map(|e| format!("{e:#}").into());
                c.contexto = r.ok().or(c.contexto.take());
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Cuánto ocupa la conversación y de cuánto. None hasta la primera respuesta.
    pub(super) fn ocupado(&self) -> Option<(u64, u64)> {
        // El tope que importa es el de /context: la ventana o, si es menor, el punto en el que claude compacta.
        let tope = self.contexto.as_ref().map(|c| c.max_tokens).filter(|t| *t > 0);
        let tope = tope.unwrap_or(self.estado.ventana);
        (self.estado.usados > 0 && tope > 0).then_some((self.estado.usados, tope))
    }

    /// Sin modo elegido claude arranca en automático, igual que en la terminal.
    pub(super) fn modo(&self) -> &'static Modo {
        let v = if self.sesion.perm_mode.is_empty() {
            "auto"
        } else {
            &self.sesion.perm_mode
        };
        MODOS.iter().find(|m| m.valor == v).unwrap_or(&MODOS[0])
    }

    pub(super) fn nombre_modelo(&self) -> String {
        let usado = self.sesion.status.as_ref().map(|s| s.model.clone()).filter(|m| !m.is_empty());
        let modelo = match self.sesion.model.as_str() {
            "" => usado.or(self.catalogo.de_la_cuenta().map(Into::into)),
            m => Some(self.catalogo.nombre(m).unwrap_or(m).to_string()),
        };
        let modelo = modelo.unwrap_or(tr!("Modelo de la cuenta").into());
        match self.sesion.effort.as_str() {
            "" => modelo,
            e => format!("{modelo} · {}", nombre_nivel(e)),
        }
    }

    // ---------------------------------------------------------------- cómo se ve

    /// Un botón del pie que despliega algo. Abierto no escucha clics: el que lo cierra no tiene que volver a abrirlo.
    pub(super) fn boton_capa(&self, c: Capa, a_la_derecha: bool, dentro: Div, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let abierta = self.capa == Some(c);
        let panel = abierta.then(|| {
            let ancla = if a_la_derecha { Anchor::BottomRight } else { Anchor::BottomLeft };
            let capa = anchored().anchor(ancla).snap_to_window_with_margin(px(8.)).child(self.panel(c, cx));
            let d = div().absolute().top(med(-6.));
            let d = if a_la_derecha { d.right_0() } else { d.left_0() };
            d.child(deferred(capa).priority(2))
        });
        let ayuda = match c {
            Capa::Permisos => tr!("Qué puede hacer Claude sin preguntar"),
            Capa::Modelo => tr!("Modelo y pensamiento"),
            Capa::Contexto => tr!("Cuánto del contexto ocupa la conversación"),
            Capa::Lectura => tr!("Tamaño del texto y ancho"),
        };
        let t = cx.global::<Tema>();
        let encima = t.encima;
        div()
            .id(("capa", c as usize))
            .relative()
            .flex()
            // Sin lugar se acortan los nombres; los iconos y el botón de mandar quedan enteros.
            .map(|d| {
                if matches!(c, Capa::Permisos | Capa::Modelo) {
                    d.min_w_0()
                } else {
                    d.flex_none()
                }
            })
            .items_center()
            .h(med(28.))
            .px_2()
            .rounded_md()
            .text_size(med(12.5))
            .text_color(t.apagado)
            .cursor_pointer()
            .hover(move |d| d.bg(encima))
            .when(abierta, |d| d.bg(encima))
            .when(!abierta, |d| d.tooltip(cartel(ayuda)))
            .when(!abierta, |d| d.on_click(cx.listener(move |x, _, _, cx| x.abrir_capa(c, cx))))
            .child(dentro.min_w_0().flex().items_center().gap(med(6.)))
            .children(panel)
    }

    fn panel(&self, c: Capa, cx: &mut Context<Self>) -> AnyElement {
        let dentro = match c {
            Capa::Permisos => self.panel_permisos(cx),
            Capa::Modelo => self.panel_modelo(cx),
            Capa::Contexto => self.panel_contexto(cx),
            Capa::Lectura => self.panel_lectura(cx),
        };
        let t = cx.global::<Tema>();
        div()
            .id("panel")
            .occlude()
            .flex()
            .flex_col()
            .p_1()
            .rounded_lg()
            .bg(t.flota)
            .border_1()
            .border_color(t.linea_flota)
            .shadow_lg()
            .text_size(med(13.5))
            .text_color(t.texto)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down_out(cx.listener(|x, _, _, cx| {
                x.capa = None;
                cx.notify();
            }))
            .child(dentro)
            .into_any_element()
    }

    fn opcion(
        &self,
        i: usize,
        ic: &'static str,
        titulo: String,
        detalle: String,
        vigente: bool,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let t = cx.global::<Tema>();
        piezas::fila(i, ic, titulo, detalle, self.marcada == i, t)
            .child(div().w(med(16.)).flex_none().children(vigente.then(|| icono("tilde", t.acento))))
            .on_hover(cx.listener(move |c, si: &bool, _, cx| {
                if *si && c.marcada != i {
                    c.marcada = i;
                    cx.notify();
                }
            }))
            .on_click(cx.listener(move |c, _, _, cx| {
                c.marcada = i;
                c.elegir_marcada(cx);
            }))
    }

    fn panel_permisos(&self, cx: &Context<Self>) -> Div {
        let vigente = self.modo().valor;
        let filas = MODOS
            .iter()
            .enumerate()
            .map(|(i, m)| self.opcion(i, m.icono, tr!(m.nombre).into(), tr!(m.detalle).into(), m.valor == vigente, cx));
        div().w(med(500.)).children(filas)
    }

    fn panel_modelo(&self, cx: &Context<Self>) -> Div {
        let opciones = self.catalogo.opciones();
        let filas = opciones.iter().enumerate().map(|(i, o)| {
            self.opcion(
                i,
                "chip",
                o.texto.to_string(),
                o.detalle.to_string(),
                o.valor == self.sesion.model,
                cx,
            )
        });
        let filas: Vec<_> = filas.collect();
        let t = cx.global::<Tema>();
        let e = self.catalogo.esfuerzos(&self.sesion.model);
        let actual = match (e.regulable, self.esfuerzo.read(cx).valor()) {
            (false, _) => tr!("Este modelo no lo regula").to_string(),
            (_, "") if !e.base.is_empty() => trf!("Por defecto ({})", "Default ({})", e.base),
            (_, "") => tr!("Por defecto").into(),
            (_, v) => nombre_nivel(v),
        };
        let esfuerzo = div()
            .flex()
            .flex_col()
            .gap_2()
            .px_3()
            .py_2()
            .child(
                div()
                    .flex()
                    .justify_between()
                    .child(div().text_color(t.apagado).child(tr!("Pensamiento")))
                    .child(actual),
            )
            .child(self.esfuerzo.clone());
        let libre = !self.trabajando();
        // El renglón del aviso está siempre: que aparezca al empezar un turno movería todo lo de arriba.
        let aviso = if libre {
            tr!("Cambiar el pensamiento reinicia a Claude con la misma conversación.")
        } else {
            tr!("Se puede cambiar cuando Claude termine el turno.")
        };
        div()
            .w(med(460.))
            .child(piezas::apagable(
                div()
                    .child(div().id("modelos").max_h(med(300.)).overflow_y_scroll().children(filas))
                    .child(div().h(med(1.)).my_1().bg(t.linea))
                    .child(piezas::apagable(esfuerzo, e.regulable)),
                libre,
            ))
            .child(div().px_3().pb_2().text_size(med(12.)).text_color(t.apagado).child(aviso))
    }

    fn panel_contexto(&self, cx: &Context<Self>) -> Div {
        let t = cx.global::<Tema>();
        let (usados, tope) = self.ocupado().unwrap_or_default();
        let c = self.contexto.clone().unwrap_or_default();
        let total = if c.total_tokens > 0 { c.total_tokens } else { usados };
        let pct = total as f32 * 100. / tope.max(1) as f32;
        let fila = |n: &str, valor: String| {
            div()
                .flex()
                .justify_between()
                .child(categoria(n).to_string())
                .child(div().text_color(t.apagado).child(valor))
        };
        let nota = |s: SharedString| div().text_size(med(12.)).text_color(t.apagado).child(s);
        let (difieren, cuentan): (Vec<_>, Vec<_>) = c.categories.iter().partition(|c| c.kind == "deferred");
        let espera = c.categories.is_empty() && self.sin_contexto.is_none();
        div()
            .w(med(320.))
            .flex()
            .flex_col()
            .gap_2()
            .p_3()
            .child(
                div()
                    .flex()
                    .justify_between()
                    .child(tr!("Contexto"))
                    .child(trf!("{} de {}", "{} of {}", miles(total), miles(tope))),
            )
            .child(piezas::barra(pct, piezas::nivel(pct, t), t))
            .children(self.sin_contexto.clone().map(nota))
            .when(espera, |d| d.child(nota(tr!("Calculando el detalle…").into())))
            .children(cuentan.iter().map(|c| {
                let por = c.tokens as f32 * 100. / tope.max(1) as f32;
                fila(&c.name, format!("{}%", crate::idioma::decimal(por.into(), 1)))
            }))
            .when(!difieren.is_empty(), |d| {
                d.child(nota(tr!("Se cargan cuando hacen falta: no cuentan en el total.").into()))
                    .children(difieren.iter().map(|c| fila(&c.name, miles(c.tokens))))
            })
    }

    fn panel_lectura(&self, cx: &Context<Self>) -> Div {
        let t = cx.global::<Tema>();
        let l = *cx.global::<Lectura>();
        let rotulo = |s: &'static str| div().text_color(t.apagado).child(s);
        let anchos = Lectura::ANCHOS.map(|(nombre, ancho)| {
            piezas::segmento(nombre, tr!(nombre), 0, l.ancho == ancho, t)
                .on_click(cx.listener(move |_, _, _, cx| cx.emit(Suceso::Lectura(Lectura { ancho, ..l }))))
        });
        div()
            .w(med(440.))
            .flex()
            .flex_col()
            .gap_3()
            .p_3()
            .child(
                div()
                    .flex()
                    .justify_between()
                    .child(rotulo(tr!("Tamaño del texto")))
                    .child(div().text_size(med(12.)).text_color(t.apagado).child(tr!("Ctrl + y Ctrl −"))),
            )
            .child(self.letra.clone())
            .child(rotulo(tr!("Ancho de la columna")))
            .child(div().flex().h(med(30.)).p(med(2.)).rounded_md().bg(t.encima).children(anchos))
    }

    /// Un aro que se llena con lo que ocupa la conversación.
    pub(super) fn aro(&self, cx: &App) -> Option<(f32, impl IntoElement + use<>)> {
        let (usados, tope) = self.ocupado()?;
        let pct = (usados as f32 * 100. / tope as f32).min(100.);
        let t = cx.global::<Tema>();
        let (fondo, lleno) = (t.linea, piezas::nivel(pct, t));
        let dibujo = canvas(
            |_, _, _| (),
            move |caja, _, window, _| {
                let (centro, radio) = (caja.center(), caja.size.width / 2. - px(1.5) * zoom(window));
                arco(window, centro, radio, 0.999, fondo);
                arco(window, centro, radio, (pct / 100.).clamp(0.01, 0.999), lleno);
            },
        )
        .size(med(16.));
        Some((pct, dibujo))
    }
}

/// Un arco desde arriba, en el sentido del reloj.
fn arco(window: &mut Window, centro: gpui::Point<Pixels>, radio: Pixels, parte: f32, c: Hsla) {
    let a = parte * std::f32::consts::TAU;
    let mut p = PathBuilder::stroke(px(2.5) * zoom(window));
    p.move_to(point(centro.x, centro.y - radio));
    let fin = point(centro.x + radio * a.sin(), centro.y - radio * a.cos());
    p.arc_to(point(radio, radio), px(0.), parte > 0.5, true, fin);
    if let Ok(p) = p.build() {
        window.paint_path(p, c);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn los_numeros_grandes_se_leen_de_un_vistazo() {
        assert_eq!(
            [999, 1000, 45_600, 200_000, 1_250_000].map(miles),
            ["999", "1k", "45,6k", "200k", "1,2M"]
        );
    }
}
