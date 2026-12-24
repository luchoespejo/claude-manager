//! Entrar desde el celular u otra PC, por Tailscale: el permiso, qué falta para que funcione y el código para vincular.
use gpui::{Bounds, canvas, fill, point, size};
use qrcodegen::{QrCode, QrCodeEcc};

use super::*;
use crate::{
    medida::med,
    piezas::{Llave, ajuste, chico, llave, subtitulo},
};

pub(super) const REMOTO: &str = "remoto";
const MARGEN_QR: i32 = 4; // en módulos: con menos, algunas cámaras no lo encuentran
const LADO_QR: f32 = 232.;

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Tailscale {
    installed: bool,
    running: bool,
    dns_name: String,
    login: String,
    serving: bool,
    funnel: bool,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Permiso {
    enabled: bool,
    allowed_users: String,
}

/// Sin `Debug` a propósito: `link_url` lleva la clave con la que se vincula un dispositivo.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Remoto {
    settings: Permiso,
    link_url: String,
    tailscale: Tailscale,
    port: u16,
}

#[derive(Default)]
pub(super) struct Celular {
    remoto: Option<Result<Remoto, String>>,
    lee: Option<Task<()>>,
    a_la_vista: bool, // el código; se tapa al salir de la sección
}

struct Paso {
    titulo: &'static str,
    detalle: String,
    listo: bool,
    comando: Option<String>,
}

/// Qué hace falta para llegar a esta PC, en el orden en que se hace. Se corta en el primero que falta: los otros dependen de él.
fn pasos(ts: &Tailscale, puerto: u16) -> Vec<Paso> {
    let paso = |titulo, listo, bien: String, mal: &str, comando: Option<String>| Paso {
        titulo,
        detalle: if listo { bien } else { mal.into() },
        listo,
        comando: comando.filter(|_| !listo),
    };
    let todos = [
        paso(
            tr!("Tailscale instalado"),
            ts.installed,
            tr!("La red privada por la que se llega a esta PC.").into(),
            tr!("Es la red privada por la que se llega a esta PC. Se baja de tailscale.com/download, acá y en el celular."),
            None,
        ),
        paso(
            tr!("Sesión iniciada"),
            ts.running,
            trf!("Como {}.", "As {}.", ts.login),
            tr!("Iniciá sesión con la misma cuenta que en el celular. En una terminal:"),
            Some("tailscale up".into()),
        ),
        paso(
            tr!("Nombre de esta PC"),
            !ts.dns_name.is_empty(),
            ts.dns_name.clone(),
            tr!("Activá MagicDNS y HTTPS en la consola de Tailscale, en la parte DNS."),
            None,
        ),
        paso(
            tr!("Entrada segura"),
            ts.serving,
            tr!("Abierta solo para tus dispositivos de Tailscale.").into(),
            tr!("Se crea una sola vez. En una terminal:"),
            Some(format!("tailscale serve --bg {puerto}")),
        ),
    ];
    let hasta = todos.iter().position(|p| !p.listo).map_or(todos.len(), |i| i + 1);
    todos.into_iter().take(hasta).collect()
}

/// Siempre negro sobre blanco, sea cual sea el tema: es lo que las cámaras leen.
fn codigo(url: &str) -> Option<impl IntoElement + use<>> {
    let qr = QrCode::encode_text(url, QrCodeEcc::Medium).ok()?;
    let pintar = move |caja: Bounds<gpui::Pixels>, _: (), window: &mut Window, _: &mut App| {
        // Cada módulo mide una cantidad entera de píxeles de la pantalla: si no, quedan rayas entre ellos.
        let escala = window.scale_factor();
        let modulos = qr.size() + 2 * MARGEN_QR;
        let lado = (f32::from(caja.size.width) * escala / modulos as f32).floor().max(1.);
        let sobra = (f32::from(caja.size.width) * escala - lado * modulos as f32) / 2.;
        let en = |inicio: gpui::Pixels, i: i32| px(((f32::from(inicio) * escala + sobra).round() + lado * (i + MARGEN_QR) as f32) / escala);
        window.paint_quad(fill(caja, gpui::white()));
        for y in 0..qr.size() {
            for x in (0..qr.size()).filter(|x| qr.get_module(*x, y)) {
                let origen = point(en(caja.left(), x), en(caja.top(), y));
                window.paint_quad(fill(Bounds::new(origen, size(px(lado / escala), px(lado / escala))), gpui::black()));
            }
        }
    };
    Some(canvas(|_, _, _| (), pintar).size_full())
}

impl Ventana {
    /// Le pregunta a Tailscale, que puede tardar unos segundos: mientras tanto queda a la vista lo anterior.
    pub(super) fn leer_remoto(&mut self, cx: &mut Context<Self>) {
        let s = self.serv.clone();
        let t = cx.background_executor().spawn(async move { s.leer("/api/remote") });
        self.pantalla.celular.lee = Some(cx.spawn(async move |this, cx| {
            let r = t.await.map_err(|e| format!("{e:#}"));
            this.update(cx, |v, cx| {
                v.pantalla.celular.remoto = Some(r);
                v.pantalla.celular.lee = None;
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    pub(super) fn tapar_codigo(&mut self) {
        self.pantalla.celular.a_la_vista = false;
    }

    pub(super) fn ajustes_celular(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.global::<Tema>();
        let c = &self.pantalla.celular;
        let r = match &c.remoto {
            None => return vacia(tr!("Consultando a Tailscale…"), t),
            Some(Err(e)) => return falla(e.clone(), t).into_any_element(),
            Some(Ok(r)) => r,
        };
        let (ts, si) = (&r.tailscale, r.settings.enabled);
        let permitir = Llave {
            titulo: tr!("Permitir entrar"),
            detalle: tr!("Quien entra maneja las sesiones y sus terminales, y ve sus archivos, los pull requests, Jira y el baúl. Los ajustes se cambian solo desde esta PC.").into(),
            si,
            // Apagarlo tiene que poder hacerse siempre.
            activa: si || ts.running,
            color: t.acento,
        };
        let cambiar = cx.listener(move |v, _, window, cx| v.permitir_remoto(!si, window, cx));
        let usuarios = r.settings.allowed_users.clone();
        let quien = if usuarios.is_empty() {
            tr!("Nadie todavía. Al permitirlo queda tu usuario de Tailscale.").to_string()
        } else {
            usuarios.clone()
        };
        let editar = chico("ce-quien", tr!("Cambiar…"), t)
            .on_click(cx.listener(move |v, _, window, cx| v.cambiar_permitidos(&usuarios, si, window, cx)));
        let lee = c.lee.is_some();
        let consultar = chico("ce-leer", if lee { tr!("Consultando…") } else { tr!("Volver a consultar") }, t).map(|d| {
            if lee {
                d.opacity(0.5).cursor_default()
            } else {
                d.on_click(cx.listener(|v, _, _, cx| v.leer_remoto(cx)))
            }
        });
        let funnel = ts.funnel.then(|| {
            let que = tr!(
                "Funnel está activo: publica esta PC en internet. Los pedidos que llegan por ahí se rechazan igual, pero conviene apagarlo:"
            );
            div()
                .flex()
                .flex_col()
                .gap_2()
                .py_2()
                .child(div().text_color(t.mal).child(que))
                .child(self.comando("tailscale funnel off".into(), cx))
        });
        div()
            .flex()
            .flex_col()
            .px_5()
            .children(funnel)
            .child(llave(permitir, &self.pantalla.focos[REMOTO], window, t, cambiar))
            .child(ajuste(tr!("Quién puede entrar"), quien, editar, t))
            .child(
                div()
                    .flex()
                    .items_end()
                    .justify_between()
                    .child(subtitulo(tr!("Lo que hace falta")))
                    .child(consultar),
            )
            .children(pasos(ts, r.port).into_iter().map(|p| self.fila_paso(p, cx)))
            .child(subtitulo(tr!("Vincular un dispositivo")))
            .child(self.vincular_uno(r, cx))
            .into_any_element()
    }

    fn fila_paso(&self, p: Paso, cx: &Context<Self>) -> impl IntoElement + use<> {
        let t = cx.global::<Tema>();
        let (ic, c) = if p.listo { ("tilde", t.bien) } else { ("alerta", t.aviso) };
        div()
            .flex()
            .flex_none()
            .gap_3()
            .py(med(8.))
            .child(div().pt(med(2.)).child(icono(ic, c).size(med(15.))))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(p.titulo)
                    .child(div().text_size(med(12.)).text_color(t.apagado).child(p.detalle))
                    .children(p.comando.map(|x| div().pt_2().child(self.comando(x, cx)))),
            )
    }

    /// Algo para correr en una terminal, listo para llevárselo.
    fn comando(&self, texto: String, cx: &Context<Self>) -> impl IntoElement + use<> {
        let t = cx.global::<Tema>();
        let copia = texto.clone();
        div()
            .flex()
            .items_center()
            .gap_2()
            .pl_3()
            .pr_1()
            .py_1()
            .rounded_md()
            .border_1()
            .border_color(t.linea)
            .child(div().flex_1().min_w_0().font_family(t.fuente.family.clone()).child(texto))
            .child(
                accion(SharedString::from(format!("copiar-{copia}")), "copiar", t.apagado, t)
                    .tooltip(cartel(tr!("Copiar")))
                    .on_click(cx.listener(move |v, _, _, cx| v.copiar(&copia, cx))),
            )
    }

    fn vincular_uno(&self, r: &Remoto, cx: &Context<Self>) -> AnyElement {
        let t = cx.global::<Tema>();
        if !r.settings.enabled || r.link_url.is_empty() || !r.tailscale.serving {
            let falta = if r.link_url.is_empty() || !r.tailscale.serving {
                tr!("El código aparece cuando esté todo lo de arriba.")
            } else {
                tr!("El código aparece al permitir la entrada.")
            };
            return div().py_2().text_color(t.apagado).child(falta).into_any_element();
        }
        let ver = self.pantalla.celular.a_la_vista;
        let mostrar =
            chico("ce-ver", if ver { tr!("Ocultar") } else { tr!("Mostrar el código") }, t).on_click(cx.listener(|v, _, _, cx| {
                v.pantalla.celular.a_la_vista ^= true;
                cx.notify();
            }));
        let url = r.link_url.clone();
        let copiar = chico("ce-url", tr!("Copiar el enlace"), t).on_click(cx.listener(move |v, _, _, cx| v.copiar(&url, cx)));
        let rotar =
            chico("ce-rotar", tr!("Desvincular todos…"), t).on_click(cx.listener(|v, _, window, cx| v.desvincular_todos(window, cx)));
        div()
            .flex()
            .flex_col()
            .child(ajuste(
                tr!("Con la cámara o la app"),
                tr!("En el celular, con Tailscale prendido, escaneá el código. Quien lo vea puede vincularse si también está entre los que pueden entrar."),
                mostrar,
                t,
            ))
            .when(ver, |d| {
                d.children(codigo(&r.link_url).map(|c| {
                    div()
                        .flex()
                        .py_3()
                        .child(div().flex_none().size(med(LADO_QR)).rounded_lg().overflow_hidden().child(c))
                }))
            })
            .child(ajuste(tr!("En otra PC"), tr!("El mismo enlace, para abrirlo en su navegador."), copiar, t))
            .child(ajuste(
                tr!("Dispositivos vinculados"),
                tr!("Cada uno se renueva al usarlo; tras 30 días sin entrar hay que vincularlo de nuevo."),
                rotar,
                t,
            ))
            .into_any_element()
    }

    fn permitir_remoto(&mut self, si: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Ok(r)) = &mut self.pantalla.celular.remoto else { return };
        // El servidor no acepta permitirlo sin decir a quién: la primera vez es la persona que está acá.
        let quien = Some(&r.settings.allowed_users)
            .filter(|u| !u.is_empty())
            .unwrap_or(&r.tailscale.login)
            .clone();
        if si && quien.is_empty() {
            return self.cambiar_permitidos("", true, window, cx);
        }
        r.settings.enabled = si;
        r.settings.allowed_users = quien.clone();
        if !si {
            self.tapar_codigo();
        }
        cx.notify();
        let volver = cx.weak_entity();
        let si_falla = move |cx: &mut Context<Self>| {
            cx.defer(move |cx| {
                volver.update(cx, |v, cx| v.leer_remoto(cx)).ok();
            })
        };
        let cuerpo = json!({"remote": {"enabled": si, "allowedUsers": quien}});
        self.pedir_o("PUT", "/api/settings".into(), cuerpo, si_falla, cx);
    }

    fn cambiar_permitidos(&mut self, actual: &str, si: bool, window: &mut Window, cx: &mut Context<Self>) {
        let armar = move |f: &Formulario, cx: &App| -> Result<Trabajo, SharedString> {
            let quien = f.valor("quien", cx);
            if si && quien.is_empty() {
                return Err(tr!("Poné al menos un usuario, o apagá «Permitir entrar».").into());
            }
            let cuerpo = json!({"remote": {"enabled": si, "allowedUsers": quien}});
            Ok(Box::new(move |s| s.pedir::<Value>("PUT", "/api/settings", cuerpo)))
        };
        let listo: Listo = Rc::new(|v, _, _, cx| {
            v.leer_remoto(cx);
            v.contar(tr!("Guardado"), cx);
        });
        let f = cx.new(|cx| {
            Formulario::new(tr!("Quién puede entrar"), tr!("Guardar"), armar, listo, cx)
                .texto(tr!(
                    "Usuarios de Tailscale, separados por coma. Además, cada dispositivo tiene que vincularse con el código."
                ))
                .campo("quien", tr!("Usuarios"), tr!("nombre@mail.com"), actual, cx)
        });
        self.abrir_formulario(f, window, cx);
    }

    fn desvincular_todos(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let texto =
            tr!("Todos los celulares y las PCs vinculados dejan de poder entrar, y el código cambia. Hay que vincularlos de nuevo.");
        let d = cx.new(|cx| Dialogo::confirmar(tr!("¿Desvincular todos los dispositivos?"), texto, tr!("Desvincular"), cx));
        let hacer = |v: &mut Self, _: String, _: bool, _: &mut Window, cx: &mut Context<Self>| {
            v.hacer(
                |s| s.enviar("POST", "/api/remote/rotate", json!({})).map(|_| Value::Null),
                |v, _, cx| {
                    v.leer_remoto(cx);
                    v.contar(tr!("Dispositivos desvinculados"), cx);
                },
                cx,
            );
        };
        self.preguntar(d, Box::new(hacer), window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn completo() -> Tailscale {
        Tailscale {
            installed: true,
            running: true,
            dns_name: "pc.red.ts.net".into(),
            login: "ana@mail.com".into(),
            serving: true,
            funnel: false,
        }
    }

    #[test]
    fn los_pasos_se_cortan_en_el_que_falta() {
        let ver = |ts: &Tailscale| pasos(ts, 8790).iter().map(|p| p.listo).collect::<Vec<_>>();
        assert_eq!(ver(&Tailscale::default()), [false]);
        let sin_sesion = Tailscale {
            running: false,
            ..completo()
        };
        assert_eq!(ver(&sin_sesion), [true, false]);
        let sin_nombre = Tailscale {
            dns_name: String::new(),
            ..completo()
        };
        assert_eq!(ver(&sin_nombre), [true, true, false]);
        assert_eq!(ver(&completo()), [true; 4]);
    }

    #[test]
    fn el_comando_va_solo_en_el_que_falta() {
        let ts = Tailscale {
            serving: false,
            ..completo()
        };
        let comandos: Vec<_> = pasos(&ts, 8791).into_iter().filter_map(|p| p.comando).collect();
        assert_eq!(comandos, ["tailscale serve --bg 8791"]);
    }
}
