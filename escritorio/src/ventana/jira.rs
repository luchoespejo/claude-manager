//! Jira visto desde la ventana: las cuentas en la lista de la izquierda, las novedades y qué se puede hacer con una tarjeta.
use std::rc::Rc;

use gpui::{Pixels, Point};

use super::*;
use crate::{
    eleccion::Eleccion,
    jira::{Detalle, Novedad, Paso, Persona, Tarjeta, Vinculada, de_etapa, panel::Conteo, vincular::Vincular},
    medida::med,
    menu::Item,
    nueva::{
        Encargo,
        encargo::{self, recortar},
    },
    selector::Opcion,
};

const MAX_SESIONES: usize = 25;

/// Lo que distingue a un cambio de otro en Jira.
struct Escritura {
    titulo: String,
    texto: &'static str,
    ahora: (&'static str, String),
    rotulo: &'static str,
    boton: &'static str,
    falta: &'static str,
    ruta: String,
    campo: &'static str,
    hecho: &'static str,
}

impl Ventana {
    pub fn guardar_jira(&mut self, cx: &mut Context<Self>) {
        self.acomodo.jira = self.jira.read(cx).costumbres.clone();
        self.acomodo.guardar();
    }

    pub(super) fn poner_vinculadas(&mut self, cx: &mut Context<Self>) {
        let con_tarjeta = self.estado.sessions.iter().filter_map(|s| {
            let j = s.jira.as_ref()?;
            let v = Vinculada {
                clave: j.key.clone(),
                sesion: s.id.clone(),
                nombre: s.titulo(),
            };
            Some((j.account.clone(), v))
        });
        let v = con_tarjeta.collect();
        self.jira.update(cx, |j, cx| j.poner_vinculadas(v, cx));
    }

    pub(super) fn ver_jira(&mut self, cuenta: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.centro = Centro::Jira;
        self.solo = false;
        self.jira.update(cx, |j, cx| j.mostrar(cuenta, cx));
        self.volver_al_medio(window, cx);
        cx.notify();
    }

    /// Muestra una tarjeta en la pantalla de su cuenta. Alcanza con que tenga la clave: lo demás se pide.
    pub fn ver_tarjeta(&mut self, cuenta: &str, x: Tarjeta, window: &mut Window, cx: &mut Context<Self>) {
        self.ver_jira(cuenta, window, cx);
        self.jira.update(cx, |j, cx| j.abrir_clave(x, window, cx));
    }

    pub fn ver_novedad(&mut self, n: &Novedad, window: &mut Window, cx: &mut Context<Self>) {
        let x = Tarjeta {
            key: n.key.clone(),
            summary: n.summary.clone(),
            url: n.url.clone(),
            ..Default::default()
        };
        self.ver_tarjeta(&n.account, x, window, cx);
        let id = n.id.clone();
        self.jira.update(cx, |j, cx| j.vistas(vec![id], cx));
    }

    /// Un solo cartel aunque lleguen varias: los demás quedan en «Novedades» de la cuenta.
    pub fn contar_novedades(&mut self, nuevas: &[Novedad], cx: &mut Context<Self>) {
        let Some(n) = nuevas.first().cloned() else { return };
        let texto = match nuevas.len() {
            1 => format!("{}\n{}", n.texto(), n.summary),
            2 => trf!("{}, y otra novedad en Jira", "{}, and one more Jira update", n.texto()),
            c => trf!("{}, y otras {} novedades en Jira", "{}, and {} more Jira updates", n.texto(), c - 1),
        };
        let ver: Accion = Rc::new(move |v, window, cx| v.ver_novedad(&n, window, cx));
        self.mostrar_aviso(texto.into(), false, Some((tr!("Ver"), ver)), cx);
    }

    /// Abre el formulario de sesión con la tarjeta cargada. El detalle se pide en el momento: la rama y el primer mensaje los arma el servidor.
    pub fn trabajar_tarjeta(&mut self, cuenta: &str, clave: &str, window: &mut Window, cx: &mut Context<Self>) {
        let (s, cuenta) = (self.serv.clone(), cuenta.to_string());
        let ruta = format!("/api/jira/accounts/{cuenta}/issues/{clave}");
        let t = cx.background_executor().spawn(async move { s.leer::<Detalle>(&ruta) });
        cx.spawn_in(window, async move |this, cx| {
            let r = t.await;
            this.update_in(cx, |v, window, cx| match r {
                Ok(d) => v.encargar_tarjeta(cuenta, d, window, cx),
                Err(e) => v.avisar(trf!("No se pudo leer la tarjeta: {e:#}", "Couldn't read the issue: {e:#}"), cx),
            })
            .ok();
        })
        .detach();
    }

    fn encargar_tarjeta(&mut self, cuenta: String, d: Detalle, window: &mut Window, cx: &mut Context<Self>) {
        let x = d.tarjeta;
        let proyecto = x.key.split('-').next().unwrap_or_default();
        let recordar = format!("jira:{cuenta}:{proyecto}");
        let e = Encargo {
            titulo: trf!("Trabajar {} con Claude", "Work on {} with Claude", x.key),
            ruta: "/api/jira/open".into(),
            carpeta: self.acomodo.carpetas.get(&recordar).cloned().unwrap_or_default(),
            clave: recordar,
            nombre: recortar(&format!("{} · {}", x.key, x.summary)),
            mensaje: d.prompt,
            tarjeta: Some(encargo::Tarjeta {
                cuenta,
                clave: x.key,
                rama: d.branch,
            }),
            ..Default::default()
        };
        self.abrir_nueva(None, window, cx);
        self.en_nueva(cx, |n, cx| n.encargar(e, cx));
    }

    /// Sin tarjeta, suelta la que tenga.
    pub fn vincular(&mut self, sesion: &str, a: Option<(String, String)>, cx: &mut Context<Self>) {
        let ruta = format!("/api/sessions/{sesion}/jira");
        match a {
            Some((cuenta, clave)) => self.pedir("PUT", ruta, json!({"account": cuenta, "key": clave}), cx),
            None => self.pedir("DELETE", ruta, json!({}), cx),
        }
    }

    fn elegir_tarjeta(&mut self, sesion: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(s) = self.una(sesion) else { return };
        let (serv, cuentas) = (self.serv.clone(), self.jira.read(cx).cuentas.clone());
        let x = cx.new(|cx| Vincular::new(serv, &s, &cuentas, cx));
        Self::atender(&x, window, cx);
        let foco = x.read(cx).foco(cx);
        self.abrir_modal(x.into(), foco, window, cx);
    }

    /// Para el menú de una sesión: elegirle una tarjeta o, si ya tiene, qué hacer con ella.
    pub(super) fn item_tarjeta(&self, s: &Sesion, cx: &App) -> Item {
        let sin_cuentas = self.jira.read(cx).cuentas.is_empty();
        let elegir = |texto: &'static str| {
            let id = s.id.clone();
            Item::new(texto, move |v, window, cx| v.elegir_tarjeta(&id, window, cx)).apagado(sin_cuentas)
        };
        let Some(j) = &s.jira else {
            return elegir(tr!("Vincular una tarjeta…")).icono("tarjeta");
        };
        let (cuenta, clave, id) = (j.account.clone(), j.key.clone(), s.id.clone());
        let ver = Item::new(tr!("Ver en Jira"), move |v, window, cx| {
            let x = Tarjeta {
                key: clave.clone(),
                ..Default::default()
            };
            v.ver_tarjeta(&cuenta, x, window, cx);
        });
        let soltar = Item::new(tr!("Desvincular", "Unlink"), move |v, _, cx| v.vincular(&id, None, cx)).raya();
        Item::sub(
            trf!("Tarjeta {}", "Issue {}", j.key),
            vec![ver, elegir(tr!("Cambiar por otra…")), soltar],
        )
        .icono("tarjeta")
    }

    // ---------------------------------------------------------------- escribir en Jira: siempre se ve qué cambia antes de mandarlo

    pub fn mover_tarjeta(&mut self, cuenta: &str, x: &Tarjeta, window: &mut Window, cx: &mut Context<Self>) {
        self.pasar_tarjeta(cuenta, x, None, window, cx);
    }

    /// Con `a`, solo los cambios que llevan a ese estado: es donde se la soltó en el tablero.
    pub fn pasar_tarjeta(&mut self, cuenta: &str, x: &Tarjeta, a: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        let t = cx.global::<Tema>();
        let tintas = ["todo", "doing", "done"].map(|e| (e, de_etapa(e, t)));
        let ruta = format!("/api/jira/accounts/{cuenta}/issues/{}", x.key);
        let de = format!("{ruta}/transitions");
        let vacio = match a {
            Some(a) => trf!(
                "Jira no permite pasar {} de «{}» a «{a}».",
                "Jira doesn't allow moving {} from “{}” to “{a}”.",
                x.key,
                x.status
            ),
            None => tr!("Jira no ofrece cambios de estado para esta tarjeta.").into(),
        };
        let (con_destino, a) = (a.is_some(), a.map(String::from));
        let traer = move |s: &Servidor, _: &str| {
            let pasos = s.leer::<Option<Vec<Paso>>>(&de)?.unwrap_or_default();
            Ok(pasos
                .iter()
                .filter(|p| a.as_ref().is_none_or(|a| *a == p.to))
                .map(|p| {
                    let c = tintas.iter().find(|x| x.0 == p.category).unwrap_or(&tintas[0]).1;
                    // El nombre del paso se dice solo si agrega algo: muchas veces es el mismo del estado.
                    let paso = if p.name == p.to { "" } else { &p.name };
                    Opcion::new(&p.id, &p.to).color(c).detalle(paso)
                })
                .collect())
        };
        let serv = self.serv.clone();
        let e = cx.new(|cx| Eleccion::new(serv, vacio, traer, cx).con_una_alcanza(con_destino));
        self.escribir_tarjeta(
            cuenta,
            x,
            Escritura {
                titulo: trf!("Cambiar el estado de {}", "Change the status of {}", x.key),
                texto: tr!("Esto cambia la tarjeta en Jira, a tu nombre. No se puede deshacer desde acá."),
                ahora: (tr!("Estado actual"), x.status.clone()),
                rotulo: tr!("Pasar a"),
                boton: tr!("Cambiar en Jira"),
                falta: tr!("Elegí a qué estado pasa."),
                ruta: format!("{ruta}/transition"),
                campo: "transition",
                hecho: tr!("pasó a"),
            },
            e,
            window,
            cx,
        );
    }

    pub fn reasignar_tarjeta(&mut self, cuenta: &str, x: &Tarjeta, window: &mut Window, cx: &mut Context<Self>) {
        let ruta = format!("/api/jira/accounts/{cuenta}/issues/{}", x.key);
        let (de, ahora) = (format!("{ruta}/assignees"), x.assignee.clone());
        let traer = move |s: &Servidor, texto: &str| {
            let gente = s.leer_con::<Option<Vec<Persona>>>(&de, &[("q", texto)])?.unwrap_or_default();
            let una = |p: &Persona| Opcion::new(&p.account_id, &p.name).detalle(if p.name == ahora { tr!("la tiene ahora") } else { "" });
            Ok(gente.iter().map(una).collect())
        };
        let serv = self.serv.clone();
        let e = cx.new(|cx| {
            Eleccion::new(serv, tr!("Jira no encontró a nadie para asignar."), traer, cx).con_buscador(tr!("Buscar por nombre"), cx)
        });
        self.escribir_tarjeta(
            cuenta,
            x,
            Escritura {
                titulo: trf!("Reasignar {}", "Reassign {}", x.key),
                texto: tr!("Esto cambia la tarjeta en Jira, a tu nombre."),
                ahora: (tr!("Asignada a"), x.quien().to_string()),
                rotulo: tr!("Nueva persona asignada"),
                boton: tr!("Reasignar en Jira"),
                falta: tr!("Elegí una persona."),
                ruta: format!("{ruta}/assign"),
                campo: "accountId",
                hecho: tr!("ahora es de"),
            },
            e,
            window,
            cx,
        );
    }

    fn escribir_tarjeta(
        &mut self,
        cuenta: &str,
        x: &Tarjeta,
        e: Escritura,
        lista: Entity<Eleccion>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let de = lista.clone();
        let armar = move |f: &Formulario, cx: &App| -> Result<Trabajo, SharedString> {
            let valor = f.valor("cual", cx);
            if valor.is_empty() {
                return Err(e.falta.into());
            }
            // Vuelve con el nombre de lo elegido, para contarlo.
            let nombre = de.read(cx).elegida().map_or(String::new(), |o| o.texto.to_string());
            let (ruta, cuerpo) = (e.ruta.clone(), json!({e.campo: valor, "confirm": true}));
            Ok(Box::new(move |s| s.enviar("POST", &ruta, cuerpo).map(|_| json!(nombre))))
        };
        let (cuenta, clave) = (cuenta.to_string(), x.key.clone());
        let listo: Listo = Rc::new(move |v, nombre, window, cx| {
            let nombre = nombre.as_str().unwrap_or_default();
            v.decir(format!("{clave} {} {nombre}", e.hecho), cx);
            v.jira.update(cx, |j, cx| j.cambiada(&cuenta, &clave, nombre, window, cx));
        });
        let f = cx.new(|cx| {
            Formulario::new(e.titulo, e.boton, armar, listo, cx)
                .texto(e.texto)
                .dato(tr!("Tarjeta"), x.summary.clone())
                .dato(e.ahora.0, e.ahora.1)
                .eleccion("cual", e.rotulo, lista, cx)
        });
        self.abrir_formulario(f, window, cx);
    }

    /// Cómo trabajar una tarjeta: ir a la sesión que ya la tiene, abrir otra o vincularla a una abierta.
    pub fn items_trabajar(&self, cuenta: &str, x: &Tarjeta, cx: &App) -> Vec<Item> {
        let ir = |texto: String, id: String| Item::new(texto, move |v, window, cx| v.elegir(id.clone(), window, cx)).icono("claude");
        let mut items = vec![];
        let mut suyas = self.jira.read(cx).sesiones(cuenta, &x.key);
        if self.en_sesion() {
            suyas.retain(|s| Some(&s.sesion) != self.elegida.as_ref()); // ya se está ahí
        }
        match suyas.as_slice() {
            [] => {}
            [s] => items.push(ir(trf!("Ir a la sesión «{}»", "Go to session “{}”", s.nombre), s.sesion.clone())),
            varias => {
                let cada = varias.iter().map(|s| ir(s.nombre.clone(), s.sesion.clone())).collect();
                items.push(Item::sub(tr!("Ir a la sesión"), cada).icono("claude"));
            }
        }
        let (c, k) = (cuenta.to_string(), x.key.clone());
        let abrir = Item::new(tr!("Abrir una sesión con esta tarjeta…"), move |v, window, cx| {
            v.trabajar_tarjeta(&c, &k, window, cx)
        });
        items.push(abrir.icono("mas"));

        let suya = |s: &Sesion| s.jira.as_ref().is_some_and(|j| j.account == cuenta && j.key == x.key);
        let unir = |texto: String, s: &Sesion| {
            let (id, a) = (s.id.clone(), (cuenta.to_string(), x.key.clone()));
            Item::new(texto, move |v: &mut Self, _: &mut Window, cx: &mut Context<Self>| {
                v.vincular(&id, Some(a.clone()), cx)
            })
        };
        // Vincular reemplaza a la que tenga: se dice cuál.
        let con = |s: &Sesion| {
            s.jira
                .as_ref()
                .map_or(s.titulo(), |j| trf!("{} (ahora {})", "{} (now {})", s.titulo(), j.key))
        };
        let actual = self.sesion();
        if let Some(s) = actual {
            items.push(if suya(s) {
                let id = s.id.clone();
                Item::new(
                    trf!("Desvincular de «{}»", "Unlink from “{}”", s.titulo()),
                    move |v, _, cx| v.vincular(&id, None, cx),
                )
                .icono("tarjeta")
            } else {
                unir(trf!("Vincular a {}", "Link to {}", con(s)), s).icono("tarjeta")
            });
        }
        let otras: Vec<Item> = self
            .estado
            .sessions
            .iter()
            .filter(|s| !suya(s) && actual.is_none_or(|a| a.id != s.id))
            .take(MAX_SESIONES)
            .map(|s| unir(con(s), s))
            .collect();
        if !otras.is_empty() {
            let texto = if actual.is_some() {
                tr!("Vincular a otra sesión")
            } else {
                tr!("Vincular a una sesión")
            };
            items.push(Item::sub(texto, otras).icono("tarjeta"));
        }
        items
    }

    pub fn menu_tarjeta(&mut self, cuenta: &str, x: &Tarjeta, donde: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let copiar = |texto: &'static str, que: String| Item::new(texto, move |v, _, cx| v.copiar(&que, cx)).icono("copiar");
        let mut items = self.items_trabajar(cuenta, x, cx);
        let cambiar = |texto: &'static str, hace: fn(&mut Self, &str, &Tarjeta, &mut Window, &mut Context<Self>)| {
            let (c, x) = (cuenta.to_string(), x.clone());
            Item::new(texto, move |v, window, cx| hace(v, &c, &x, window, cx))
        };
        items.push(cambiar(tr!("Cambiar el estado…"), Self::mover_tarjeta).icono("mover").raya());
        items.push(cambiar(tr!("Reasignar…"), Self::reasignar_tarjeta).icono("persona"));
        let web = x.url.clone();
        items.push(
            Item::new(tr!("Abrir en Jira"), move |v, _, cx| v.abrir_en("browser", &web, cx))
                .icono("afuera")
                .raya(),
        );
        items.push(copiar(tr!("Copiar la clave"), x.key.clone()).raya());
        items.push(copiar(tr!("Copiar el título"), x.summary.clone()));
        items.push(copiar(tr!("Copiar la clave y el título"), format!("{} {}", x.key, x.summary)));
        items.push(copiar(tr!("Copiar el link"), x.url.clone()));
        self.abrir_menu(x.key.clone(), items, donde, window, cx);
    }

    /// Una fila por cuenta: cuántas tarjetas hay sin terminar y si pasó algo.
    pub(super) fn filas_jira(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let j = self.jira.read(cx);
        let cuentas = j.cuentas.clone();
        let datos: Vec<_> = cuentas.iter().map(|c| (j.conteo(&c.id), j.sin_ver(&c.id))).collect();
        let actual = (self.centro == Centro::Jira).then(|| j.cual.clone());
        let t = cx.global::<Tema>();
        let cada = cuentas.into_iter().zip(datos).map(|(c, (conteo, sin_ver))| {
            let chica = |c: Hsla| div().flex_none().text_size(med(11.)).text_color(c);
            let ayuda = match (&conteo, sin_ver) {
                (Conteo::Falla(e), _) => trf!("No se pudo consultar Jira: {e}", "Couldn't reach Jira: {e}"),
                (_, 1) => tr!("Una novedad sin ver").into(),
                (_, n) if n > 1 => trf!("{n} novedades sin ver", "{n} unseen updates"),
                _ => trf!("Tus tarjetas sin terminar en {}", "Your unfinished issues in {}", c.name),
            };
            let id = c.id.clone();
            fila(format!("jira-{}", c.id), med(30.), med(8.), actual.as_ref() == Some(&c.id), t)
                .child(icono("tarjeta", legible(&c.color, t)).size(med(15.)))
                .child(nombre(&c.name))
                .when(sin_ver > 0, |d| {
                    d.child(
                        chica(acercar(t.aviso, t))
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(icono("campana", t.aviso).size(med(12.)))
                            .child(sin_ver.to_string()),
                    )
                })
                .map(|d| match conteo {
                    Conteo::Activas(n) if n > 0 => d.child(chica(t.apagado).child(n.to_string())),
                    Conteo::Falla(_) => d.child(icono("alerta", t.aviso)),
                    _ => d,
                })
                .tooltip(cartel(ayuda))
                .on_click(cx.listener(move |v, _, window, cx| v.ver_jira(&id, window, cx)))
                .into_any_element()
        });
        cada.collect()
    }
}
