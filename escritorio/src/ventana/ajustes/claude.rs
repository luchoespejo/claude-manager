//! Las cuentas de Claude: agregar una, iniciar sesión y quitarla de la lista. El inicio de sesión lo hace claude en una terminal; por acá
//! nunca pasa una clave.
use super::*;
use crate::{
    menu::Item,
    piezas::{chico, fila_con, insignia},
    selector::Opcion,
    texto::llano,
    ventana::consumo::cuantas_abiertas,
};

/// Lo que acepta el servidor: es parte del nombre de una carpeta.
const MAX_CLAVE: usize = 24;
const MAX_NOMBRE: usize = 30;

/// «Mi Empresa» → «mi-empresa».
fn clave_de(nombre: &str) -> String {
    let limpio = llano(nombre).replace(|c: char| !c.is_ascii_alphanumeric(), " ");
    let clave = limpio.split_whitespace().collect::<Vec<_>>().join("-");
    clave[..clave.len().min(MAX_CLAVE)].trim_end_matches('-').into() // solo quedan ASCII: se puede cortar en cualquier lado
}

impl Ventana {
    /// Le pregunta a claude por cada cuenta. Tarda cerca de un segundo por cada una: van a la vez y se muestran a medida que llegan.
    pub(super) fn leer_planes(&mut self, cx: &mut Context<Self>) {
        for nombre in self.cuentas.keys().cloned() {
            let (s, ruta) = (self.serv.clone(), format!("/api/profiles/{nombre}/auth"));
            let t = cx.background_executor().spawn(async move { s.leer::<Plan>(&ruta).ok() });
            cx.spawn(async move |this, cx| {
                let p = t.await;
                this.update(cx, |v, cx| {
                    v.pantalla.planes.insert(nombre, p);
                    cx.notify();
                })
                .ok();
            })
            .detach();
        }
    }

    pub(super) fn ajustes_claude(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.global::<Tema>();
        let filas = self.en_orden().into_iter().map(|c| self.fila_claude(c, cx));
        div()
            .flex()
            .flex_col()
            .child(div().flex().flex_col().gap_1().px_2().children(filas))
            .child(div().flex().px_5().pt_4().child(
                chico("cc-nueva", tr!("Agregar una cuenta…"), t).on_click(cx.listener(|v, _, window, cx| v.agregar_claude(window, cx))),
            ))
            .into_any_element()
    }

    fn fila_claude(&self, c: &Cuenta, cx: &Context<Self>) -> AnyElement {
        let t = cx.global::<Tema>();
        let plan = self.pantalla.planes.get(&c.name);
        let (quien, falta) = match plan {
            None => (tr!("Consultando…").to_string(), false),
            Some(Some(p)) if p.logged_in => {
                let partes = [p.email.as_str(), p.plan.as_str()];
                (partes.into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · "), false)
            }
            Some(Some(_)) => (tr!("Sin iniciar sesión").into(), true),
            // claude contesta igual si no hay sesión iniciada que si falla: no se puede afirmar cuál de las dos es.
            Some(None) => (tr!("Sin iniciar sesión, o claude no respondió").into(), true),
        };
        let detalle = format!("{quien} · {}", cuantas_abiertas(self.abiertas_de(&c.name)));
        let (c1, c2, c3, cuenta) = (c.clone(), c.clone(), c.clone(), c.name.clone());
        let marca = insignia(c.nombre(), color(&c.color, t.apagado), t);
        fila_con(
            SharedString::from(format!("cc-{}", c.name)),
            marca,
            c.nombre().into(),
            detalle,
            false,
            t,
        )
        .when(falta, |d| {
            d.child(
                chico("cc-entrar", tr!("Iniciar sesión…"), t).on_click(cx.listener(move |v, _, window, cx| {
                    cx.stop_propagation();
                    v.nueva_con(&cuenta, window, cx);
                    v.contar(tr!("Al abrirse la terminal, escribí /login si claude no te lo pide solo"), cx);
                })),
            )
        })
        .child(
            accion("cc-menu", "puntos", t.apagado, t)
                .tooltip(cartel(tr!("Más opciones")))
                .on_click(cx.listener(move |v, e: &gpui::ClickEvent, window, cx| {
                    cx.stop_propagation();
                    v.menu_claude(&c1, e.position(), window, cx)
                })),
        )
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |v, e: &gpui::MouseDownEvent, window, cx| v.menu_claude(&c2, e.position, window, cx)),
        )
        .on_click(cx.listener(move |v, e: &gpui::ClickEvent, window, cx| v.menu_claude(&c3, e.position(), window, cx)))
        .into_any_element()
    }

    fn menu_claude(&mut self, c: &Cuenta, donde: gpui::Point<gpui::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let (cuenta, quitar) = (c.name.clone(), c.clone());
        let impide = match (c.se_puede_quitar(), self.abiertas_de(&c.name)) {
            (false, _) => Some(tr!("Quitar: está en el archivo de cuentas")),
            (true, 1..) => Some(tr!("Quitar: primero cerrá sus sesiones")),
            _ => None,
        };
        let items = vec![
            Item::new(
                tr!("Nueva sesión con esta cuenta"),
                move |v: &mut Self, window: &mut Window, cx: &mut Context<Self>| v.nueva_con(&cuenta, window, cx),
            )
            .icono("mas"),
            Item::new(
                tr!("Ver el consumo"),
                |v: &mut Self, window: &mut Window, cx: &mut Context<Self>| v.abrir_panel(Panel::Consumo, window, cx),
            )
            .icono("reloj"),
            Item::new(
                impide.unwrap_or(tr!("Quitar de la lista")),
                move |v: &mut Self, window: &mut Window, cx: &mut Context<Self>| v.quitar_claude(&quitar, window, cx),
            )
            .icono("borrar")
            .peligro()
            .apagado(impide.is_some())
            .raya(),
        ];
        self.abrir_menu(c.nombre().to_string(), items, donde, window, cx);
    }

    fn agregar_claude(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let t = cx.global::<Tema>();
        let libre = COLORES
            .iter()
            .find(|x| !self.cuentas.values().any(|c| c.color == x.0))
            .unwrap_or(&COLORES[0])
            .0;
        let colores = COLORES
            .iter()
            .map(|(k, n)| Opcion::new(k, tr!(n)).color(color(k, t.acento)))
            .collect();
        let armar = |f: &Formulario, cx: &App| -> Result<Trabajo, SharedString> {
            let (nombre, escrita) = (f.valor("nombre", cx), f.valor("clave", cx));
            if nombre.is_empty() {
                return Err(tr!("Falta el nombre.").into());
            }
            if nombre.chars().count() > MAX_NOMBRE {
                return Err(trf!(
                    "El nombre va hasta {MAX_NOMBRE} letras.",
                    "The name can have up to {MAX_NOMBRE} characters."
                )
                .into());
            }
            let clave = clave_de(if escrita.is_empty() { &nombre } else { &escrita });
            if clave.is_empty() {
                return Err(tr!("Escribí una carpeta con letras o números.").into());
            }
            if !escrita.is_empty() && clave != escrita {
                return Err(trf!(
                    "La carpeta va en minúsculas, números y guiones: {clave}.",
                    "The folder takes lowercase letters, numbers and hyphens: {clave}."
                )
                .into());
            }
            let cuerpo =
                json!({"name": clave, "label": nombre, "color": f.valor("color", cx), "share": !f.valor("comparte", cx).is_empty()});
            Ok(Box::new(move |s| s.enviar("POST", "/api/profiles", cuerpo).map(|_| Value::Null)))
        };
        let listo = Self::al_guardar(tr!("Cuenta agregada. Falta iniciar sesión"));
        let f = cx.new(|cx| {
            Formulario::new(tr!("Agregar una cuenta de Claude"), tr!("Agregar"), armar, listo, cx)
                .texto(tr!(
                    "Crea su carpeta en esta PC. Después iniciás sesión desde una terminal, como siempre."
                ))
                .campo("nombre", tr!("Nombre"), tr!("Trabajo"), "", cx)
                .selector("color", "Color", colores, libre, cx)
                .campo("clave", tr!("Carpeta ~/.claude-"), tr!("Vacía: sale del nombre"), "", cx)
                .llave(
                    "comparte",
                    tr!("Compartir skills, agentes, comandos, plugins y ajustes"),
                    tr!("Son enlaces a ~/.claude: la cuenta ve lo mismo, sin copiar nada."),
                    true,
                    cx,
                )
        });
        self.abrir_formulario(f, window, cx);
    }

    fn quitar_claude(&mut self, c: &Cuenta, window: &mut Window, cx: &mut Context<Self>) {
        let d = cx.new(|cx| {
            Dialogo::confirmar(
                trf!(
                    "¿Quitar la cuenta «{}» de la lista?",
                    "Remove the account “{}” from the list?",
                    c.nombre()
                ),
                tr!("Su carpeta y su inicio de sesión quedan en la PC. Si la volvés a agregar con la misma carpeta, sigue donde estaba."),
                tr!("Quitar de la lista"),
                cx,
            )
        });
        let ruta = format!("/api/profiles/{}", c.name);
        let hacer = move |v: &mut Self, _: String, _: bool, _: &mut Window, cx: &mut Context<Self>| {
            v.hacer(move |s| s.borrar(&ruta), |v, _, cx| v.leer_ajustes(cx), cx);
        };
        self.preguntar(d, Box::new(hacer), window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_carpeta_sale_del_nombre() {
        assert_eq!(clave_de("Mi Empresa Ñandú"), "mi-empresa-nandu");
        assert_eq!(clave_de("  --Trabajo (2) "), "trabajo-2");
        assert_eq!(clave_de("日本"), "");
        assert_eq!(clave_de("abcdefghijklmnopqrstuvw xyz"), "abcdefghijklmnopqrstuvw");
    }
}
