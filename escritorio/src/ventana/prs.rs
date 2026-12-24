//! Los pull requests, vistos desde la ventana: qué se ve en el medio, qué se puede hacer con uno y cómo se responde en GitHub.
use std::rc::Rc;

use gpui::{Pixels, Point};

use super::*;
use crate::{
    medida::{self, med},
    menu::Item,
    nueva::{Encargo, encargo::recortar},
    prs::{Pr, Revisor, repos::ElegirRepos},
    selector::Opcion,
};

/// Qué ocupa el medio de la ventana.
#[derive(Clone, PartialEq, Default)]
pub(super) enum Centro {
    #[default]
    Sesion,
    Prs,
    Jira, // qué cuenta, lo sabe su pantalla
    Ajustes,
}

const MAX_MENSAJE: usize = 10_000; // lo que acepta el servidor
const MAX_SESIONES: usize = 25;

impl Ventana {
    pub fn servidor(&self) -> Servidor {
        self.serv.clone()
    }

    pub(super) fn en_sesion(&self) -> bool {
        self.centro == Centro::Sesion
    }

    /// Vuelve a la conversación que se miraba.
    pub fn ver_sesion(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.centro = Centro::Sesion;
        self.depurar_novedades();
        self.volver_al_medio(window, cx);
        cx.notify();
    }

    pub(super) fn ver_prs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.centro = Centro::Prs;
        self.solo = false;
        self.bandeja.update(cx, |b, cx| b.mostrar(cx));
        self.volver_al_medio(window, cx);
        cx.notify();
    }

    pub fn guardar_bandeja(&mut self, cx: &mut Context<Self>) {
        self.acomodo.bandeja = self.bandeja.read(cx).costumbre.clone();
        self.acomodo.guardar();
    }

    pub fn elegir_repos(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (s, b) = (self.serv.clone(), self.bandeja.read(cx));
        let (duenos, ocultos, abiertos) = (b.duenos().to_vec(), b.ocultos().clone(), b.abiertos());
        let listo: Listo = Rc::new(|v, _, _, cx| v.bandeja.update(cx, |b, cx| b.cargar(false, cx)));
        let e = cx.new(|cx| ElegirRepos::new(s, duenos, ocultos, abiertos, listo, cx));
        Self::atender(&e, window, cx);
        let foco = e.read(cx).buscador.read(cx).foco.clone();
        self.abrir_modal(e.into(), foco, window, cx);
    }

    // ---------------------------------------------------------------- menús

    pub fn menu_pr(&mut self, p: &Pr, donde: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let (web, link, rama, repo) = (p.url.clone(), p.url.clone(), p.head.clone(), p.repo.clone());
        let bandeja = self.bandeja.downgrade();
        let items = vec![
            Item::sub(tr!("Revisar con Claude"), self.items_revisores(p, cx)).icono("claude"),
            self.item_mandar(p),
            Item::sub(tr!("Responder en GitHub"), self.items_decidir(p)).icono("pr"),
            Item::new(tr!("Abrir en GitHub"), move |v, _, cx| v.abrir_en("browser", &web, cx))
                .icono("afuera")
                .raya(),
            Item::new(tr!("Copiar el link"), move |v, _, cx| v.copiar(&link, cx)).icono("copiar"),
            Item::new(tr!("Copiar la rama"), move |v, _, cx| v.copiar(&rama, cx)).icono("rama"),
            Item::new(tr!("Ocultar este repo de la bandeja"), move |_, _, cx| {
                bandeja.update(cx, |b, cx| b.ocultar(|o| o.ocultar(&repo), cx)).ok();
            })
            .icono("ojo")
            .raya(),
        ];
        self.abrir_menu(format!("{} #{}", p.repo, p.number), items, donde, window, cx);
    }

    /// Con quién revisarlo: una sesión nueva por revisor, o una que ya esté abierta.
    pub fn items_revisar(&self, p: &Pr, cx: &App) -> Vec<Item> {
        let mut v = self.items_revisores(p, cx);
        v.push(self.item_mandar(p).raya());
        v
    }

    fn items_revisores(&self, p: &Pr, cx: &App) -> Vec<Item> {
        self.bandeja
            .read(cx)
            .revisores()
            .into_iter()
            .map(|r| {
                let p = p.clone();
                Item::new(r.name.clone(), move |v, window, cx| v.revisar(&p, &r, window, cx)).icono("claude")
            })
            .collect()
    }

    /// Lleva submenú: no puede ir adentro de otro, el menú abre un solo nivel.
    fn item_mandar(&self, p: &Pr) -> Item {
        let vivas = self.estado.sessions.iter().filter(|s| s.kind == "claude" && s.alive);
        let abiertas: Vec<Item> = vivas
            .take(MAX_SESIONES)
            .map(|s| {
                let (p, id, nombre) = (p.clone(), s.id.clone(), s.titulo());
                Item::new(s.titulo(), move |v, window, cx| v.mandar_pr(&p, &id, &nombre, window, cx))
            })
            .collect();
        let hay = !abiertas.is_empty();
        Item::sub(tr!("Mandarlo a una sesión abierta"), abiertas)
            .icono("enviar")
            .apagado(!hay)
    }

    pub fn items_decidir(&self, p: &Pr) -> Vec<Item> {
        let uno = |texto: &'static str, evento: &'static str, ic: &'static str| {
            let p = p.clone();
            Item::new(texto, move |v, window, cx| v.responder_pr(&p, evento, window, cx)).icono(ic)
        };
        // GitHub no deja aprobar ni pedir cambios en un PR propio.
        let suyo = |i: Item| if p.mine { i.apagado(true).tecla(tr!("es tuyo")) } else { i };
        let m = p.clone();
        vec![
            uno(tr!("Comentar…"), "comment", "charla"),
            suyo(uno(tr!("Aprobar…"), "approve", "tilde")),
            suyo(uno(tr!("Pedir cambios…"), "request_changes", "lapiz")),
            Item::new(tr!("Mergear…"), move |v, window, cx| v.mergear(&m, window, cx))
                .icono("rama")
                .raya(),
        ]
    }

    // ---------------------------------------------------------------- revisar

    /// Dónde trabajar ese repo: la carpeta de la última vez, la de una sesión que ya esté parada ahí, o la de siempre.
    fn carpeta_de_repo(&self, repo: &str, cx: &App) -> String {
        let nombre = repo.rsplit('/').next().unwrap_or(repo);
        let es = |s: &&Sesion| {
            let de_git = s.git.as_ref().is_some_and(|g| g.name.eq_ignore_ascii_case(nombre));
            de_git || Path::new(&s.cwd).file_name().is_some_and(|n| n.eq_ignore_ascii_case(nombre))
        };
        let recordada = self.acomodo.carpetas.get(&format!("pr:{repo}")).cloned();
        let abierta = || self.estado.sessions.iter().find(es).map(|s| s.cwd.clone());
        let de_siempre = || Some(self.bandeja.read(cx).carpeta().to_string()).filter(|c| !c.is_empty());
        recordada
            .or_else(abierta)
            .or_else(de_siempre)
            .or_else(|| self.sesion().map(|s| s.cwd.clone()))
            .unwrap_or_default()
    }

    fn revisar(&mut self, p: &Pr, r: &Revisor, window: &mut Window, cx: &mut Context<Self>) {
        let corto = p.repo.rsplit('/').next().unwrap_or_default();
        let e = Encargo {
            titulo: trf!("Revisar {} #{} con Claude", "Review {} #{} with Claude", p.repo, p.number),
            ruta: format!("{}/agent", p.ruta()),
            clave: format!("pr:{}", p.repo),
            carpeta: self.carpeta_de_repo(&p.repo, cx),
            nombre: recortar(&format!("PR #{} · {corto} · {}", p.number, r.name)),
            mensaje: r.mensaje(p),
            cuenta: r.profile.clone(),
            modelo: r.model.clone(),
            esfuerzo: r.effort.clone(),
            tarjeta: None,
        };
        self.abrir_nueva(None, window, cx);
        self.en_nueva(cx, |n, cx| n.encargar(e, cx));
    }

    fn mandar_pr(&mut self, p: &Pr, id: &str, nombre: &str, window: &mut Window, cx: &mut Context<Self>) {
        let mensaje = Revisor::estandar().mensaje(p);
        let (ruta, sesion, ir) = (format!("{}/send", p.ruta()), id.to_string(), id.to_string());
        let armar = move |f: &Formulario, cx: &App| -> Result<Trabajo, SharedString> {
            let text = f.valor("mensaje", cx);
            if text.is_empty() {
                return Err(tr!("Falta el mensaje.").into());
            }
            if text.chars().count() > MAX_MENSAJE {
                return Err(tr!("El mensaje es demasiado largo.").into());
            }
            let (ruta, cuerpo) = (ruta.clone(), json!({"session": sesion, "text": text}));
            Ok(Box::new(move |s| s.pedir("POST", &ruta, cuerpo)))
        };
        let listo: Listo = Rc::new(move |v, _, window, cx| v.elegir(ir.clone(), window, cx));
        let f = cx.new(|cx| {
            Formulario::new(trf!("Mandar a «{nombre}»", "Send to “{nombre}”"), tr!("Mandar"), armar, listo, cx)
                .texto(tr!(
                    "Le llega como si lo escribieras vos. Si está trabajando, lo toma al terminar su turno."
                ))
                .largo("mensaje", tr!("Mensaje"), tr!("Qué tiene que hacer"), mensaje, cx)
        });
        self.abrir_formulario(f, window, cx);
    }

    // ---------------------------------------------------------------- responder

    /// Publica en GitHub con el usuario de la persona. Siempre con el texto a la vista antes.
    fn responder_pr(&mut self, p: &Pr, evento: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let (que, boton, texto, hecho) = match evento {
            "approve" => (
                tr!("Aprobar"),
                tr!("Aprobar en GitHub"),
                tr!("Queda tu aprobación en el PR. El texto es opcional."),
                tr!("PR aprobado"),
            ),
            "request_changes" => (
                tr!("Pedir cambios en"),
                tr!("Pedir cambios en GitHub"),
                tr!("El PR queda bloqueado hasta que el autor responda o descartes tu revisión."),
                tr!("Cambios pedidos"),
            ),
            _ => (
                tr!("Comentar"),
                tr!("Publicar el comentario"),
                tr!("Se publica como comentario de revisión en el PR."),
                tr!("Comentario publicado"),
            ),
        };
        let ruta = format!("{}/review", p.ruta());
        let armar = move |f: &Formulario, cx: &App| -> Result<Trabajo, SharedString> {
            let body = f.valor("texto", cx);
            if body.is_empty() && evento != "approve" {
                return Err(tr!("Falta el texto.").into());
            }
            let (ruta, cuerpo) = (ruta.clone(), json!({"event": evento, "body": body}));
            Ok(Box::new(move |s| s.pedir("POST", &ruta, cuerpo)))
        };
        let listo: Listo = Rc::new(move |v, _, _, cx| {
            v.contar(hecho, cx);
            v.bandeja.update(cx, |b, cx| b.cargar(true, cx));
        });
        let f = cx.new(|cx| {
            Formulario::new(format!("{que} {} #{}", p.repo, p.number), boton, armar, listo, cx)
                .texto(texto)
                .dato("Pull request", p.title.clone())
                .largo("texto", tr!("Texto"), tr!("Lo que va a leer quien lo escribió"), String::new(), cx)
        });
        self.abrir_formulario(f, window, cx);
    }

    fn mergear(&mut self, p: &Pr, window: &mut Window, cx: &mut Context<Self>) {
        let traba = p.traba();
        let ruta = format!("{}/merge", p.ruta());
        let trabado = traba.clone();
        let armar = move |f: &Formulario, cx: &App| -> Result<Trabajo, SharedString> {
            if let Some(t) = &trabado {
                return Err(t.clone().into());
            }
            let cuerpo = json!({"method": f.valor("metodo", cx), "deleteBranch": f.valor("borrar", cx) == "1"});
            let ruta = ruta.clone();
            Ok(Box::new(move |s| {
                s.pedir::<Value>("POST", &ruta, cuerpo.clone())?;
                Ok(cuerpo)
            }))
        };
        // Se recuerda lo que se usó de verdad, no lo que se tocó y se canceló.
        let listo: Listo = Rc::new(move |v, usado, _, cx| {
            v.contar(tr!("PR mergeado", "PR merged"), cx);
            v.bandeja.update(cx, |b, cx| {
                b.costumbre.metodo = usado["method"].as_str().unwrap_or("merge").into();
                b.costumbre.borrar_rama = usado["deleteBranch"] == true;
                b.cargar(true, cx);
            });
            v.guardar_bandeja(cx);
        });
        let costumbre = self.bandeja.read(cx).costumbre.clone();
        let metodos = vec![
            Opcion::new("merge", "Merge").detalle(tr!("Conserva todos los commits")),
            Opcion::new("squash", "Squash").detalle(&trf!("Un solo commit en {}", "A single commit on {}", p.base)),
            Opcion::new("rebase", "Rebase").detalle(tr!("Los commits uno detrás del otro, sin merge")),
        ];
        let f = cx.new(|cx| {
            let f = Formulario::new(
                trf!("Mergear {} #{}", "Merge {} #{}", p.repo, p.number),
                tr!("Mergear"),
                armar,
                listo,
                cx,
            )
            .texto(trf!(
                "Los cambios de {} entran en {}. No se puede deshacer desde acá.",
                "The changes from {} go into {}. It can't be undone from here.",
                p.head,
                p.base
            ))
            .dato("Pull request", p.title.clone())
            .selector("metodo", tr!("Método"), metodos, &costumbre.metodo, cx)
            .llave(
                "borrar",
                tr!("Borrar la rama después"),
                trf!("Borra {} de GitHub", "Deletes {} from GitHub", p.head),
                costumbre.borrar_rama,
                cx,
            );
            let f = match traba {
                Some(t) => f.nota(t, true),
                None => f,
            };
            p.reparos().into_iter().fold(f, |f, r| f.nota(r, false))
        });
        self.abrir_formulario(f, window, cx);
    }

    // ---------------------------------------------------------------- en la lista de la izquierda

    pub(super) fn fila_prs(&self, cx: &mut Context<Self>) -> AnyElement {
        let n = self.bandeja.read(cx).me_piden();
        let t = cx.global::<Tema>();
        let (elegida, tinta) = (self.centro == Centro::Prs, if n > 0 { acercar(t.aviso, t) } else { t.apagado });
        let ayuda = match n {
            0 => tr!("Los pull requests abiertos de tus repos").to_string(),
            1 => tr!("Un pull request espera tu revisión").into(),
            n => trf!("{n} pull requests esperan tu revisión", "{n} pull requests await your review"),
        };
        fila("prs".into(), med(30.), med(8.), elegida, t)
            .child(icono("pr", t.apagado).size(med(15.)))
            .child(nombre("Pull requests"))
            .when(n > 0, |d| {
                d.child(div().flex_none().text_size(med(11.)).text_color(tinta).child(n.to_string()))
            })
            .tooltip(cartel(ayuda))
            .on_click(cx.listener(|v, _, window, cx| v.ver_prs(window, cx)))
            .into_any_element()
    }

    /// Lo que reemplaza a la conversación, con todo el ancho para él.
    pub(super) fn dibujar_centro(&self, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let lista = if self.acomodo.oculto || self.solo { 0. } else { self.acomodo.ancho };
        let ancho = medida::ventana(window).width - lista;
        match &self.centro {
            Centro::Sesion => None,
            Centro::Prs => {
                self.bandeja.update(cx, |b, _| b.ancho = ancho);
                Some(self.bandeja.clone().into_any_element())
            }
            Centro::Jira => {
                self.jira.update(cx, |j, _| j.ancho = ancho);
                Some(self.jira.clone().into_any_element())
            }
            Centro::Ajustes => Some(self.dibujar_ajustes(window, cx)),
        }
    }
}
