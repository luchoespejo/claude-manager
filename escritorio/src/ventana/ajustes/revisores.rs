//! Los revisores de pull requests. El servidor descarta en silencio lo que no acepta (un nombre repetido, una skill mal escrita): se revisa
//! acá, para poder decirlo.
use anyhow::{Context as _, ensure};

use super::*;
use crate::{
    menu::Item,
    modelos::nombre_nivel,
    piezas::{self, chico, sin_nada},
    selector::Opcion,
};

const MODELOS: [(&str, &str); 4] = [("", "El de la cuenta"), ("opus", "Opus"), ("sonnet", "Sonnet"), ("haiku", "Haiku")];
const ESFUERZOS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];
const MAX_NOMBRE: usize = 60;
const MAX_ROL: usize = 8000;

fn skill_valida(s: &str) -> bool {
    let s = s.strip_prefix('/').unwrap_or(s);
    let suelta = |c: char| c.is_ascii_alphanumeric() || ":_-".contains(c);
    s.len() <= 64 && s.starts_with(|c: char| c.is_ascii_alphanumeric()) && s.chars().all(suelta)
}

/// Parte de la lista que tiene el servidor en ese momento, no de la que se estaba mirando.
fn cambiar(s: &Servidor, cambio: impl FnOnce(&mut Vec<Value>) -> anyhow::Result<()>) -> anyhow::Result<Value> {
    let mut todo = s.leer::<Value>("/api/settings")?;
    let mut lista = todo["prReviewers"].as_array_mut().map(std::mem::take).unwrap_or_default();
    cambio(&mut lista)?;
    s.pedir("PUT", "/api/settings", json!({"prReviewers": lista}))
}

fn lugar(lista: &[Value], nombre: &str) -> Option<usize> {
    lista
        .iter()
        .position(|r| r["name"].as_str().is_some_and(|n| n.to_lowercase() == nombre.to_lowercase()))
}

/// Pone un revisor en el lugar de `antes`, o al final si es nuevo.
fn poner(lista: &mut Vec<Value>, antes: Option<&str>, r: Value) -> anyhow::Result<()> {
    let nombre = r["name"].as_str().unwrap_or_default().to_string();
    let viejo = antes
        .map(|a| lugar(lista, a).context(tr!("Ese revisor ya no está: se quitó desde otra ventana.")))
        .transpose()?;
    ensure!(
        lugar(lista, &nombre).is_none_or(|i| Some(i) == viejo),
        tr!("Ya hay un revisor que se llama así.")
    );
    match viejo {
        Some(i) => lista[i] = r,
        None => lista.push(r),
    }
    Ok(())
}

impl Ventana {
    pub(super) fn ajustes_revisores(&self, d: &Datos, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.global::<Tema>();
        let ultimo = d.pr_reviewers.len().saturating_sub(1);
        let filas = d.pr_reviewers.iter().enumerate().map(|(i, r)| {
            let cuenta = match self.cuentas.get(&r.profile) {
                Some(c) => c.nombre().into(),
                _ if r.profile.is_empty() => tr!("la cuenta se elige al lanzarlo").into(),
                _ => r.profile.clone(),
            };
            let modelo = MODELOS
                .iter()
                .skip(1)
                .find(|m| m.0 == r.model)
                .map_or(r.model.clone(), |m| m.1.into());
            let esfuerzo = if r.effort.is_empty() {
                String::new()
            } else {
                trf!("esfuerzo {}", "{} effort", nombre_nivel(&r.effort).to_lowercase())
            };
            let detalle: Vec<String> = [r.skill.clone(), cuenta, modelo, esfuerzo]
                .into_iter()
                .filter(|x| !x.is_empty())
                .collect();
            let (r1, r2, r3) = (r.clone(), r.name.clone(), r.name.clone());
            piezas::fila(("rev", i), "robot", r.name.clone(), detalle.join(" · "), false, t)
                .child(
                    accion("rev-menu", "puntos", t.apagado, t)
                        .tooltip(cartel(tr!("Más opciones")))
                        .on_click(cx.listener(move |v, e: &gpui::ClickEvent, window, cx| {
                            cx.stop_propagation();
                            v.menu_revisor(&r2, i, ultimo, e.position(), window, cx)
                        })),
                )
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |v, e: &gpui::MouseDownEvent, window, cx| v.menu_revisor(&r3, i, ultimo, e.position, window, cx)),
                )
                .on_click(cx.listener(move |v, _, window, cx| v.editar_revisor(Some(&r1), window, cx)))
        });
        let nada = d.pr_reviewers.is_empty().then(|| {
            sin_nada(
                tr!("Todavía no hay revisores propios"),
                tr!("Mientras tanto se usa la revisión estándar: la skill /review-pr, sin un rol."),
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
                    chico("rev-nuevo", tr!("Agregar un revisor…"), t)
                        .on_click(cx.listener(|v, _, window, cx| v.editar_revisor(None, window, cx))),
                ),
            )
            .into_any_element()
    }

    fn revisores_al_dia(&mut self, cx: &mut Context<Self>) {
        self.leer_ajustes(cx);
        self.bandeja.update(cx, |b, cx| b.leer_ajustes(cx));
    }

    fn menu_revisor(
        &mut self,
        nombre: &str,
        i: usize,
        ultimo: usize,
        donde: gpui::Point<gpui::Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let correr = |baja: bool| {
            let nombre = nombre.to_string();
            move |v: &mut Self, _: &mut Window, cx: &mut Context<Self>| {
                let nombre = nombre.clone();
                let mover = move |l: &mut Vec<Value>| {
                    let i = lugar(l, &nombre).context(tr!("Ese revisor ya no está."))?;
                    let va = if baja { i + 1 } else { i.saturating_sub(1) };
                    if va < l.len() {
                        l.swap(i, va);
                    }
                    Ok(())
                };
                v.hacer(move |s| cambiar(s, mover), |v, _, cx| v.revisores_al_dia(cx), cx);
            }
        };
        let quitar = nombre.to_string();
        let items = vec![
            Item::new(tr!("Subir"), correr(false)).apagado(i == 0),
            Item::new(tr!("Bajar"), correr(true)).apagado(i == ultimo),
            Item::new(tr!("Quitar"), move |v, window, cx| v.quitar_revisor(&quitar, window, cx))
                .icono("borrar")
                .peligro()
                .raya(),
        ];
        self.abrir_menu(nombre.to_string(), items, donde, window, cx);
    }

    fn quitar_revisor(&mut self, nombre: &str, window: &mut Window, cx: &mut Context<Self>) {
        let d = cx.new(|cx| {
            Dialogo::confirmar(
                trf!("¿Quitar el revisor «{nombre}»?", "Remove the reviewer “{nombre}”?"),
                tr!("Se pierde lo que escribiste en su rol. Las revisiones que ya lanzó siguen en sus sesiones."),
                tr!("Quitar"),
                cx,
            )
        });
        let nombre = nombre.to_string();
        let hacer = move |v: &mut Self, _: String, _: bool, _: &mut Window, cx: &mut Context<Self>| {
            let sacar = move |l: &mut Vec<Value>| {
                l.retain(|r| r["name"] != nombre.as_str());
                Ok(())
            };
            v.hacer(move |s| cambiar(s, sacar), |v, _, cx| v.revisores_al_dia(cx), cx);
        };
        self.preguntar(d, Box::new(hacer), window, cx);
    }

    fn editar_revisor(&mut self, r: Option<&Revisor>, window: &mut Window, cx: &mut Context<Self>) {
        let (antes, nuevo) = (r.map(|r| r.name.clone()), r.is_none());
        let r = r.cloned().unwrap_or(Revisor {
            skill: "/review-pr".into(),
            ..Default::default()
        });
        let t = cx.global::<Tema>();
        let mut perfiles: Vec<&Cuenta> = self.cuentas.values().collect();
        perfiles.sort_by(|a, b| a.name.cmp(&b.name));
        let mut cuentas = vec![Opcion::new("", tr!("Elegirla al lanzarlo"))];
        cuentas.extend(
            perfiles
                .iter()
                .map(|c| Opcion::new(&c.name, c.nombre()).color(color(&c.color, t.apagado))),
        );
        let mut modelos: Vec<Opcion> = MODELOS.iter().map(|(k, n)| Opcion::new(k, tr!(n))).collect();
        if !MODELOS.iter().any(|m| m.0 == r.model) {
            modelos.push(Opcion::new(&r.model, &r.model)); // elegido en otro lado: si no estuviera, guardar lo cambiaría
        }
        let mut esfuerzos = vec![Opcion::new("", tr!("El de la cuenta"))];
        esfuerzos.extend(ESFUERZOS.iter().map(|e| Opcion::new(e, &nombre_nivel(e))));
        let armar = move |f: &Formulario, cx: &App| -> Result<Trabajo, SharedString> {
            let v = |k: &str| f.valor(k, cx);
            let (nombre, rol, skill) = (v("nombre"), v("rol"), v("skill"));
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
            if rol.chars().count() > MAX_ROL {
                return Err(trf!("El rol va hasta {} letras.", "The role can have up to {} characters.", MAX_ROL).into());
            }
            if !skill.is_empty() && !skill_valida(&skill) {
                return Err(tr!("La skill se escribe como el comando, sin espacios: /review-pr.").into());
            }
            if skill.is_empty() && rol.is_empty() {
                return Err(tr!("Hace falta un rol, una skill o las dos cosas.").into());
            }
            let r = json!({
                "name": nombre, "prompt": rol, "skill": skill,
                "profile": v("cuenta"), "model": v("modelo"), "effort": v("esfuerzo"),
            });
            let antes = antes.clone();
            Ok(Box::new(move |s| cambiar(s, |l| poner(l, antes.as_deref(), r))))
        };
        let listo: Listo = Rc::new(|v, _, _, cx| {
            v.revisores_al_dia(cx);
            v.contar(tr!("Revisor guardado"), cx);
        });
        let titulo = if nuevo {
            tr!("Agregar un revisor").into()
        } else {
            trf!("Editar «{}»", "Edit “{}”", r.name)
        };
        let f = cx.new(|cx| {
            Formulario::new(titulo, tr!("Guardar"), armar, listo, cx)
                .campo("nombre", tr!("Nombre"), tr!("Senior de .NET"), &r.name, cx)
                .largo("rol", tr!("Quién es y qué tiene que mirar"), tr!("Sos un revisor senior de .NET y Angular. Mirá la seguridad, el manejo de errores y los tests; separá lo que bloquea de lo opcional."), r.prompt.clone(), cx)
                .campo("skill", "Skill", "/review-pr", &r.skill, cx)
                .selector("cuenta", tr!("Cuenta de Claude"), cuentas, &r.profile, cx)
                .selector("modelo", tr!("Modelo"), modelos, &r.model, cx)
                .selector("esfuerzo", tr!("Esfuerzo"), esfuerzos, &r.effort, cx)
        });
        self.abrir_formulario(f, window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_skill_se_revisa_igual_que_en_el_servidor() {
        assert!(["/review-pr", "review-pr", "plugin:skill_2"].iter().all(|s| skill_valida(s)));
        assert!(["/", "/-x", "review pr", "//x", "revisión"].iter().all(|s| !skill_valida(s)));
    }

    #[test]
    fn un_revisor_no_pisa_a_otro() {
        let mut l = vec![json!({"name": "Uno"}), json!({"name": "Dos", "extra": 1})];
        assert!(poner(&mut l, None, json!({"name": "uno"})).is_err());
        assert!(poner(&mut l, Some("Dos"), json!({"name": "Uno"})).is_err());
        assert!(poner(&mut l, Some("Tres"), json!({"name": "Tres"})).is_err());
        poner(&mut l, Some("Uno"), json!({"name": "UNO"})).unwrap();
        poner(&mut l, None, json!({"name": "Tres"})).unwrap();
        assert_eq!(json!(l), json!([{"name": "UNO"}, {"name": "Dos", "extra": 1}, {"name": "Tres"}]));
    }
}
