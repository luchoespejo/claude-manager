//! Las cuentas de Jira: conectar una, cambiarla y elegir qué se ve de ella. El token se escribe, se manda y no vuelve: el servidor lo guarda
//! en un archivo que solo lee la persona y nunca lo devuelve.
use anyhow::{bail, ensure};

use super::*;
use crate::{
    menu::Item,
    modal::{Marca, Marcar},
    piezas::{self, chico, punto, sin_nada},
    selector::Opcion,
};

#[derive(Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct CuentaJira {
    id: String,
    name: String,
    color: String,
    site: String,
    email: String,
    has_token: bool,
    #[serde(deserialize_with = "nulo")]
    hidden: Vec<String>,
    #[serde(deserialize_with = "nulo")]
    workspaces: Vec<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Proyecto {
    key: String,
    name: String,
    hidden: bool,
    mine: usize,
}

/// Lo que contesta el servidor al probar una conexión.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Prueba {
    ok: bool,
    error: String,
    #[serde(deserialize_with = "nulo")]
    list: Vec<Proyecto>,
}

impl Prueba {
    fn revisar(self) -> anyhow::Result<Self> {
        if self.ok {
            return Ok(self);
        }
        bail!(if self.error.is_empty() {
            tr!("Jira no aceptó la conexión").into()
        } else {
            self.error
        })
    }

    /// De entrada se ven los proyectos donde ya hay tarjetas propias; si no hay en ninguno, todos.
    fn ocultos(&self) -> Vec<&str> {
        let alguna = self.list.iter().any(|p| p.mine > 0);
        self.list.iter().filter(|p| alguna && p.mine == 0).map(|p| p.key.as_str()).collect()
    }
}

fn tarjetas(n: usize) -> String {
    match n {
        0 => String::new(),
        1 => tr!("1 tarjeta tuya").into(),
        n => trf!("{n} tarjetas tuyas", "{n} issues of yours"),
    }
}

impl Ventana {
    pub(super) fn ajustes_jira(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.global::<Tema>();
        let filas = self.pantalla.cuentas.iter().map(|c| self.fila_cuenta(c, cx));
        let nada = self.pantalla.cuentas.is_empty().then(|| {
            sin_nada(
                tr!("Todavía no hay cuentas"),
                tr!("Con una conectada ves tus tarjetas, el tablero y el sprint sin salir de acá."),
                t,
            )
        });
        div()
            .flex()
            .flex_col()
            .children(nada)
            .child(div().flex().flex_col().gap_1().px_2().children(filas))
            .child(
                div().flex().px_5().pt_4().child(
                    chico("cj-nueva", tr!("Conectar una cuenta…"), t)
                        .on_click(cx.listener(|v, _, window, cx| v.editar_cuenta(None, window, cx))),
                ),
            )
            .into_any_element()
    }

    fn fila_cuenta(&self, c: &CuentaJira, cx: &Context<Self>) -> AnyElement {
        let t = cx.global::<Tema>();
        let sitio = c.site.trim_start_matches("https://");
        let mut detalle = vec![sitio.to_string(), c.email.clone()];
        let donde: Vec<&str> = self
            .estado
            .workspaces
            .iter()
            .filter(|w| c.workspaces.contains(&w.id))
            .map(|w| w.name.as_str())
            .collect();
        detalle.push(match donde.as_slice() {
            [] => tr!("en ningún workspace").into(),
            [uno] => trf!("en {uno}", "in {uno}"),
            v => trf!("en {} workspaces", "in {} workspaces", v.len()),
        });
        let (c1, c2, c3) = (c.clone(), c.clone(), c.clone());
        piezas::fila(
            SharedString::from(format!("cj-{}", c.id)),
            "tarjeta",
            c.name.clone(),
            detalle.join(" · "),
            false,
            t,
        )
        .when(!c.has_token, |d| {
            d.child(div().flex_none().text_color(acercar(t.aviso, t)).child(tr!("Falta el token")))
        })
        .child(punto(color(&c.color, t.apagado)))
        .child(
            accion("cj-menu", "puntos", t.apagado, t)
                .tooltip(cartel(tr!("Más opciones")))
                .on_click(cx.listener(move |v, e: &gpui::ClickEvent, window, cx| {
                    cx.stop_propagation();
                    v.menu_cuenta(&c1, e.position(), window, cx)
                })),
        )
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |v, e: &gpui::MouseDownEvent, window, cx| v.menu_cuenta(&c2, e.position, window, cx)),
        )
        .on_click(cx.listener(move |v, _, window, cx| v.editar_cuenta(Some(&c3), window, cx)))
        .into_any_element()
    }

    fn menu_cuenta(&mut self, c: &CuentaJira, donde: gpui::Point<gpui::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let [c1, c2, c3, c4]: [CuentaJira; 4] = std::array::from_fn(|_| c.clone());
        let items = vec![
            Item::new(tr!("Editar…"), move |v, window, cx| v.editar_cuenta(Some(&c1), window, cx)).icono("lapiz"),
            Item::new(tr!("Qué proyectos se ven…"), move |v, window, cx| {
                v.elegir_proyectos(&c2, window, cx)
            })
            .icono("ojo"),
            Item::new(tr!("En qué workspaces se usa…"), move |v, window, cx| {
                v.elegir_workspaces(&c3, window, cx)
            })
            .icono("carpeta"),
            Item::new(tr!("Quitar la cuenta"), move |v, window, cx| v.quitar_cuenta(&c4, window, cx))
                .icono("borrar")
                .peligro()
                .raya(),
        ];
        self.abrir_menu(c.name.clone(), items, donde, window, cx);
    }

    /// Cambió una cuenta: también lo tienen que saber la lista de la izquierda y el panel de la derecha.
    fn cuentas_al_dia(&mut self, cx: &mut Context<Self>) {
        self.leer_ajustes(cx);
        self.jira.update(cx, |j, cx| j.pulso(cx));
    }

    fn editar_cuenta(&mut self, c: Option<&CuentaJira>, window: &mut Window, cx: &mut Context<Self>) {
        let t = cx.global::<Tema>();
        let (id, vieja) = (c.map(|c| c.id.clone()), c.cloned().unwrap_or_default());
        let libre = COLORES
            .iter()
            .find(|x| !self.pantalla.cuentas.iter().any(|c| c.color == x.0))
            .unwrap_or(&COLORES[0]);
        let color_de = if vieja.color.is_empty() {
            libre.0.to_string()
        } else {
            vieja.color.clone()
        };
        let mut colores: Vec<Opcion> = COLORES
            .iter()
            .map(|(k, n)| Opcion::new(k, tr!(n)).color(color(k, t.acento)))
            .collect();
        if !COLORES.iter().any(|x| x.0 == color_de) {
            colores.push(Opcion::new(&color_de, tr!("El de ahora")).color(color(&color_de, t.acento)));
        }
        let ws = self.sesion().map(|s| s.workspace.clone());
        let ws = ws
            .or_else(|| self.estado.workspaces.first().map(|w| w.id.clone()))
            .unwrap_or_default();
        let (nueva, antes) = (id.is_none(), (vieja.site.clone(), vieja.email.clone()));
        let armar = move |f: &Formulario, cx: &App| -> Result<Trabajo, SharedString> {
            let v = |k: &str| f.valor(k, cx);
            let (nombre, sitio, correo, token) = (v("nombre"), v("sitio"), v("correo"), v("token"));
            for (que, falta) in [(&nombre, tr!("el nombre")), (&sitio, tr!("el sitio")), (&correo, tr!("el correo"))] {
                if que.is_empty() {
                    return Err(trf!("Falta {falta}.", "Missing: {falta}.").into());
                }
            }
            let mudada = antes != (sitio.clone(), correo.clone());
            if token.is_empty() && (nueva || mudada) {
                // Con otro sitio u otro correo el token guardado no sirve, y sin probarlo la cuenta quedaría rota.
                return Err(if nueva {
                    tr!("Falta el token.")
                } else {
                    tr!("Para cambiar el sitio o el correo hace falta el token.")
                }
                .into());
            }
            let mut cuerpo = json!({"name": nombre, "color": v("color"), "site": sitio, "email": correo});
            if !token.is_empty() {
                cuerpo["token"] = token.into();
            }
            let (id, ws) = (id.clone(), ws.clone());
            Ok(Box::new(move |s| {
                // Se prueba antes de guardar: un token mal pegado se corrige acá mismo.
                let prueba = match cuerpo.get("token") {
                    Some(_) => Some(s.pedir::<Prueba>("POST", "/api/jira/projects", cuerpo.clone())?.revisar()?),
                    None => None,
                };
                match (id, prueba) {
                    (Some(id), _) => s.pedir("PATCH", &format!("/api/jira/accounts/{id}"), cuerpo),
                    (None, p) => {
                        cuerpo["hidden"] = json!(p.as_ref().map(Prueba::ocultos).unwrap_or_default());
                        cuerpo["workspaces"] = json!([ws]);
                        s.pedir("POST", "/api/jira/accounts", cuerpo)
                    }
                }
            }))
        };
        let listo: Listo = Rc::new(move |v, r, window, cx| {
            v.cuentas_al_dia(cx);
            match serde_json::from_value::<CuentaJira>(r) {
                Ok(c) if nueva => {
                    v.contar(tr!("Cuenta conectada"), cx);
                    v.elegir_proyectos(&c, window, cx);
                }
                _ => v.contar(tr!("Cuenta guardada"), cx),
            }
        });
        let titulo = if nueva {
            tr!("Conectar una cuenta de Jira").into()
        } else {
            trf!("Editar {}", "Edit {}", vieja.name)
        };
        let guia = if vieja.has_token {
            tr!("Vacío: sigue el que está guardado")
        } else {
            tr!("Pegalo acá")
        };
        let f = cx.new(|cx| {
            Formulario::new(titulo, if nueva { tr!("Conectar") } else { tr!("Guardar") }, armar, listo, cx)
                .texto(tr!("El token se crea en id.atlassian.com, en Seguridad › Tokens de API. Se guarda solo en la PC donde corre el servidor y no se vuelve a mostrar."))
                .campo("nombre", tr!("Nombre"), tr!("Mi empresa"), &vieja.name, cx)
                .selector("color", "Color", colores, &color_de, cx)
                .campo("sitio", tr!("Sitio"), tr!("https://empresa.atlassian.net"), &vieja.site, cx)
                .campo("correo", tr!("Correo"), tr!("El de tu cuenta de Atlassian"), &vieja.email, cx)
                .secreto("token", tr!("Token de API"), guia, cx)
        });
        self.abrir_formulario(f, window, cx);
    }

    fn elegir_proyectos(&mut self, c: &CuentaJira, window: &mut Window, cx: &mut Context<Self>) {
        let ruta = format!("/api/jira/accounts/{}/projects", c.id);
        let traer = move |s: &Servidor| {
            let mut v = s.leer::<Option<Vec<Proyecto>>>(&ruta)?.unwrap_or_default();
            ensure!(!v.is_empty(), tr!("Esta cuenta no ve ningún proyecto en Jira."));
            v.sort_by(|a, b| b.mine.cmp(&a.mine).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
            let marca = |p: Proyecto| Marca {
                texto: format!("{} · {}", p.key, p.name),
                detalle: tarjetas(p.mine),
                si: !p.hidden,
                valor: p.key,
            };
            Ok(v.into_iter().map(marca).collect())
        };
        // Se guardan los ocultos: un proyecto nuevo aparece solo.
        self.marcar(
            c,
            trf!("Proyectos de {}", "Projects of {}", c.name),
            tr!("Un proyecto nuevo aparece solo."),
            traer,
            ("hidden", false),
            window,
            cx,
        );
    }

    fn elegir_workspaces(&mut self, c: &CuentaJira, window: &mut Window, cx: &mut Context<Self>) {
        let marca = |w: &Workspace| Marca {
            valor: w.id.clone(),
            texto: w.name.clone(),
            detalle: String::new(),
            si: c.workspaces.contains(&w.id),
        };
        let marcas: Vec<Marca> = self.estado.workspaces.iter().map(marca).collect();
        let traer = move |_: &Servidor| Ok(marcas);
        self.marcar(
            c,
            trf!("Dónde se usa {}", "Where {} is used", c.name),
            tr!("Ahí se le puede vincular una tarjeta a una sesión."),
            traer,
            ("workspaces", true),
            window,
            cx,
        );
    }

    /// Guarda en `campo` los tildados o, con `false`, los que quedaron sin tildar.
    #[expect(clippy::too_many_arguments, reason = "cuatro datos de la lista, más la ventana y el contexto")]
    fn marcar(
        &mut self,
        c: &CuentaJira,
        titulo: String,
        ayuda: &'static str,
        traer: impl FnOnce(&Servidor) -> anyhow::Result<Vec<Marca>> + Send + 'static,
        (campo, tildados): (&'static str, bool),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ruta = format!("/api/jira/accounts/{}", c.id);
        let armar = move |v: &[Marca]| -> Result<Trabajo, SharedString> {
            if !v.iter().any(|m| m.si) {
                return Err(tr!("Dejá al menos uno.").into());
            }
            let van: Vec<&str> = v.iter().filter(|m| m.si == tildados).map(|m| m.valor.as_str()).collect();
            let (ruta, cuerpo) = (ruta.clone(), json!({campo: van}));
            Ok(Box::new(move |s| s.pedir::<Value>("PATCH", &ruta, cuerpo)))
        };
        let listo: Listo = Rc::new(|v, _, _, cx| {
            v.cuentas_al_dia(cx);
            v.contar(tr!("Cuenta guardada"), cx);
        });
        let serv = self.serv.clone();
        let m = cx.new(|cx| Marcar::new(serv, titulo, ayuda, traer, armar, listo, cx));
        Self::atender(&m, window, cx);
        let foco = m.read(cx).buscador.read(cx).foco.clone();
        self.abrir_modal(m.into(), foco, window, cx);
    }

    fn quitar_cuenta(&mut self, c: &CuentaJira, window: &mut Window, cx: &mut Context<Self>) {
        let d = cx.new(|cx| {
            Dialogo::confirmar(
                trf!("¿Quitar la cuenta «{}»?", "Remove the account “{}”?", c.name),
                tr!("Se borran la cuenta y su token de esta PC. En Jira no cambia nada."),
                tr!("Quitar la cuenta"),
                cx,
            )
        });
        let ruta = format!("/api/jira/accounts/{}", c.id);
        let hacer = move |v: &mut Self, _: String, _: bool, _: &mut Window, cx: &mut Context<Self>| {
            v.hacer(move |s| s.borrar(&ruta), |v, _, cx| v.cuentas_al_dia(cx), cx);
        };
        self.preguntar(d, Box::new(hacer), window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn de_entrada_se_ven_los_proyectos_con_tarjetas_propias() {
        let p = |v: Value| serde_json::from_value::<Prueba>(json!({"ok": true, "list": v})).unwrap();
        let con = p(json!([{"key": "WEB", "mine": 3}, {"key": "OPS"}]));
        assert_eq!(con.ocultos(), ["OPS"]);
        assert!(p(json!([{"key": "WEB"}, {"key": "OPS"}])).ocultos().is_empty());
        assert!(p(Value::Null).ocultos().is_empty());
    }

    #[test]
    fn una_conexion_rechazada_dice_por_que() {
        let r = serde_json::from_value::<Prueba>(json!({"ok": false, "error": "token vencido"}))
            .unwrap()
            .revisar();
        assert_eq!(r.err().unwrap().to_string(), "token vencido");
    }
}
