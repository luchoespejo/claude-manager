//! La pantalla de Ajustes: las secciones a la izquierda y lo de cada una a la derecha. Lo que se prende o se elige se guarda solo; lo que
//! se escribe pasa por un formulario, que muestra el rechazo del servidor sin perder lo escrito.
mod acerca;
mod avisos;
mod celular;
mod claude;
mod jira;
mod revisores;
mod sistema;
mod terminal;
mod voz;

use std::rc::Rc;

use serde_json::Map;

use super::*;
use crate::{
    api::{Plan, Workspace, nulo},
    medida::med,
    piezas::{accion, falla, vacia},
    prs::Revisor,
};

const NAV: f32 = 208.;
const HOJA: f32 = 760.; // más ancho, el control queda lejos de su nombre

#[derive(Clone, Copy, PartialEq, Default)]
pub(super) enum Seccion {
    #[default]
    Apariencia,
    Terminal,
    Claude,
    Jira,
    Revisores,
    Avisos,
    Voz,
    Celular,
    Sistema,
    Acerca,
}

struct Ficha {
    es: Seccion,
    icono: &'static str,
    nombre: &'static str,
    detalle: &'static str,
}

const SECCIONES: [Ficha; 10] = [
    Ficha {
        es: Seccion::Apariencia,
        icono: "opciones",
        nombre: "Apariencia",
        detalle: "Los colores, el tamaño y el idioma. Cambian al instante.",
    },
    Ficha {
        es: Seccion::Terminal,
        icono: "terminal",
        nombre: "Terminal y sesiones",
        detalle: "La letra, el cursor y dónde arrancan las sesiones nuevas.",
    },
    Ficha {
        es: Seccion::Claude,
        icono: "claude",
        nombre: "Cuentas de Claude",
        detalle: "Cada una con su propio inicio de sesión, su historial y su consumo.",
    },
    Ficha {
        es: Seccion::Jira,
        icono: "tarjeta",
        nombre: "Cuentas de Jira",
        detalle: "Una por empresa. Cada una tiene su lugar en la lista de la izquierda.",
    },
    Ficha {
        es: Seccion::Revisores,
        icono: "pr",
        nombre: "Revisores de PRs",
        detalle: "Quién revisa un pull request cuando elegís «Revisar con Claude». Proponen: publicar en GitHub siempre pasa por vos.",
    },
    Ficha {
        es: Seccion::Avisos,
        icono: "campana",
        nombre: "Avisos",
        detalle: "Cuándo y dónde enterarte de lo que pasa en una sesión.",
    },
    Ficha {
        es: Seccion::Voz,
        icono: "microfono",
        nombre: "Voz",
        detalle: "Con qué se pasa a texto lo que dictás, acá y desde el celular.",
    },
    Ficha {
        es: Seccion::Celular,
        icono: "celular",
        nombre: "Celular y remoto",
        detalle: "Usar esta PC desde el celular o desde otra máquina, por Tailscale.",
    },
    Ficha {
        es: Seccion::Sistema,
        icono: "chip",
        nombre: "Sistema",
        detalle: "Claude Code y el servidor donde viven las sesiones.",
    },
    Ficha {
        es: Seccion::Acerca,
        icono: "info",
        nombre: "Acerca de",
        detalle: "Qué versión estás usando y con qué está hecha.",
    },
];

/// Para poder ir directo a una: cuál, cómo se llama y su icono.
pub(super) fn secciones() -> impl Iterator<Item = (Seccion, &'static str, &'static str)> {
    SECCIONES.iter().map(|f| (f.es, tr!(f.nombre), f.icono))
}

/// Los ajustes del servidor que se tocan acá. Los de cómo se ve la ventana están en `Ventana::ajustes`.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Datos {
    default_cwd: String,
    alerts: Map<String, Value>,
    voice: voz::Voz,
    #[serde(deserialize_with = "nulo")]
    pr_reviewers: Vec<Revisor>,
}

pub(super) struct Pantalla {
    seccion: Seccion,
    pub(super) foco: FocusHandle,
    focos: HashMap<&'static str, FocusHandle>, // de las llaves
    datos: Option<Result<Datos, String>>,      // nada hasta la primera lectura
    cuentas: Vec<jira::CuentaJira>,
    /// De las cuentas de Claude. Sin plan, claude no pudo decir con quién se inició sesión.
    planes: HashMap<String, Option<Plan>>,
    sin_cuentas: Option<String>, // por qué no se pudieron leer
    arranque: bool,
    claude: sistema::Claude,
    servidor: Option<Option<acerca::Compilado>>, // nada hasta que contesta; adentro, nada si no sabe
    celular: celular::Celular,
    voz: Option<Result<voz::Equipo, String>>,
    lee_voz: Option<Task<()>>,
}

impl Pantalla {
    pub(super) fn new(cx: &mut Context<Ventana>) -> Self {
        let llaves = avisos::LLAVES
            .iter()
            .map(|l| l.0)
            .chain([sistema::ARRANQUE, voz::RESPALDO, celular::REMOTO, terminal::PARPADEO]);
        Self {
            seccion: Seccion::default(),
            foco: cx.focus_handle(),
            focos: llaves.map(|k| (k, cx.focus_handle().tab_stop(true))).collect(),
            datos: None,
            cuentas: vec![],
            planes: HashMap::new(),
            sin_cuentas: None,
            arranque: false,
            claude: sistema::Claude::default(),
            servidor: None,
            celular: celular::Celular::default(),
            voz: None,
            lee_voz: None,
        }
    }
}

impl Ventana {
    pub(super) fn ver_ajustes_en(&mut self, s: Seccion, window: &mut Window, cx: &mut Context<Self>) {
        self.ver_seccion(s, cx);
        self.ver_ajustes(window, cx);
    }

    pub(super) fn ver_ajustes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.centro = Centro::Ajustes;
        self.solo = false;
        self.mostrar_mas_temas();
        self.leer_ajustes(cx);
        self.tapar_codigo();
        self.volver_al_medio(window, cx);
        cx.notify();
    }

    fn ver_seccion(&mut self, s: Seccion, cx: &mut Context<Self>) {
        self.pantalla.seccion = s;
        self.tapar_codigo();
        match s {
            Seccion::Sistema => self.leer_claude(cx),
            Seccion::Acerca => self.leer_acerca(cx),
            Seccion::Claude => self.leer_planes(cx),
            Seccion::Voz => self.leer_voz(cx),
            Seccion::Celular => self.leer_remoto(cx),
            _ => {}
        }
        cx.notify();
    }

    /// Se vuelve a leer al entrar y después de cada cambio: también se tocan desde la otra ventana.
    fn leer_ajustes(&mut self, cx: &mut Context<Self>) {
        let s = self.serv.clone();
        let t = cx.background_executor().spawn(async move {
            let todo = s.leer::<Value>("/api/settings")?;
            let cuentas = s.leer::<Option<Vec<jira::CuentaJira>>>("/api/jira/accounts")?;
            // Aparte: si el archivo de cuentas está roto, el resto de los ajustes se tiene que poder usar igual.
            let claude = s.leer::<Vec<Cuenta>>("/api/profiles").map_err(|e| format!("{e:#}"));
            let arranque = s.leer::<Value>("/api/autostart").is_ok_and(|v| v["on"] == true);
            anyhow::Ok((
                serde_json::from_value(todo.clone())?,
                serde_json::from_value(todo)?,
                cuentas,
                claude,
                arranque,
            ))
        });
        cx.spawn(async move |this, cx| {
            let r = t.await;
            this.update(cx, |v, cx| {
                match r {
                    Ok((datos, ajustes, cuentas, claude, arranque)) => {
                        let p = &mut v.pantalla;
                        (p.datos, p.cuentas, p.arranque) = (Some(Ok(datos)), cuentas.unwrap_or_default(), arranque);
                        v.pantalla.sin_cuentas = match claude {
                            Ok(c) => {
                                v.cuentas = c.into_iter().map(|c| (c.name.clone(), c)).collect();
                                None
                            }
                            Err(e) => Some(e),
                        };
                        if v.pantalla.seccion == Seccion::Claude {
                            v.leer_planes(cx);
                        }
                        v.ajustes_de_afuera(ajustes, cx);
                    }
                    Err(e) => v.pantalla.datos = Some(Err(format!("{e:#}"))),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Lo que hacen los formularios de acá cuando el servidor aceptó.
    fn al_guardar(que: &'static str) -> Listo {
        Rc::new(move |v, _, _, cx| {
            v.leer_ajustes(cx);
            v.contar(que, cx);
        })
    }

    fn tecla_ajustes(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let i = SECCIONES.iter().position(|f| f.es == self.pantalla.seccion).unwrap_or(0);
        let ir = |i: usize| SECCIONES[i.min(SECCIONES.len() - 1)].es;
        match e.keystroke.key.as_str() {
            "escape" => self.ver_sesion(window, cx),
            "up" => self.ver_seccion(ir(i.saturating_sub(1)), cx),
            "down" => self.ver_seccion(ir(i + 1), cx),
            "tab" if e.keystroke.modifiers.shift => window.focus_prev(cx),
            "tab" => window.focus_next(cx),
            _ => return,
        }
        cx.stop_propagation();
    }

    pub(super) fn dibujar_ajustes(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let actual = self.pantalla.seccion;
        let f = SECCIONES.iter().find(|f| f.es == actual).unwrap_or(&SECCIONES[0]);
        let cuerpo = match (actual, &self.pantalla.datos) {
            (Seccion::Apariencia, _) => self.apariencia(cx),
            (Seccion::Acerca, _) => vec![self.ajustes_acerca(cx)],
            (_, None) => vec![vacia(tr!("Leyendo los ajustes…"), cx.global::<Tema>())],
            (_, Some(Err(e))) => vec![falla(e.clone(), cx.global::<Tema>()).into_any_element()],
            (Seccion::Terminal, Some(Ok(d))) => vec![self.ajustes_terminal(d, window, cx)],
            (Seccion::Claude, _) if let Some(e) = &self.pantalla.sin_cuentas => {
                vec![falla(e.clone(), cx.global::<Tema>()).into_any_element()]
            }
            (Seccion::Claude, _) => vec![self.ajustes_claude(cx)],
            (Seccion::Jira, _) => vec![self.ajustes_jira(cx)],
            (Seccion::Revisores, Some(Ok(d))) => vec![self.ajustes_revisores(d, cx)],
            (Seccion::Avisos, Some(Ok(d))) => vec![self.ajustes_avisos(d, window, cx)],
            (Seccion::Voz, Some(Ok(d))) => vec![self.ajustes_voz(d, window, cx)],
            (Seccion::Celular, _) => vec![self.ajustes_celular(window, cx)],
            (Seccion::Sistema, _) => vec![self.ajustes_sistema(window, cx)],
        };
        let t = cx.global::<Tema>();
        let secciones = SECCIONES.iter().map(|f| {
            let es = f.es;
            fila(tr!(f.nombre).into(), med(34.), med(10.), es == actual, t)
                .child(icono(f.icono, t.apagado).size(med(15.)))
                .child(nombre(tr!(f.nombre)))
                .on_click(cx.listener(move |v, _, _, cx| v.ver_seccion(es, cx)))
        });
        let nav = div()
            .w(med(NAV))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .py_4()
            .border_r_1()
            .border_color(t.linea)
            .child(
                div()
                    .px_4()
                    .pb_3()
                    .text_size(med(17.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr!("Ajustes")),
            )
            .children(secciones);
        let titulo = div()
            .flex_none()
            .px_5()
            .pb_4()
            .child(div().text_size(med(17.)).font_weight(FontWeight::SEMIBOLD).child(tr!(f.nombre)))
            .child(div().pt_1().text_color(t.apagado).child(tr!(f.detalle)));
        let hoja = div()
            .id(("ajustes", actual as usize)) // cada sección tiene su desplazamiento
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_y_scroll()
            .child(
                div()
                    .max_w(med(HOJA))
                    .flex()
                    .flex_col()
                    .px_3()
                    .pt_4()
                    .pb_8()
                    .child(titulo)
                    .children(cuerpo),
            );
        div()
            .size_full()
            .flex()
            .track_focus(&self.pantalla.foco)
            .on_key_down(cx.listener(Self::tecla_ajustes))
            .child(nav)
            .child(hoja)
            .into_any_element()
    }
}
