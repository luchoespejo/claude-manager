//! Cómo va un sprint. Los números los cuenta el servidor, que son los mismos que ve el celular; acá está cómo se leen.
use serde::Deserialize;

use crate::{api::nulo, fecha};

const DIA: i64 = 86_400_000;

#[derive(Clone, Default, Debug, Deserialize)]
#[serde(default)]
pub struct Datos {
    pub id: i64,
    pub name: String,
    pub start: i64, // milisegundos; 0 si Jira no lo tiene
    pub end: i64,
    pub goal: String,
}

#[derive(Clone, Copy, Default, Debug, Deserialize)]
#[serde(default)]
pub struct Cuantas {
    pub todo: usize,
    pub doing: usize,
    pub done: usize,
    pub cancelled: usize,
}

#[derive(Clone, Default, Debug, Deserialize)]
#[serde(default)]
pub struct Espera {
    pub name: String,
    pub count: usize,
}

/// Lo abierto, partido entre lo que está en la mano del equipo y lo que espera a otros.
#[derive(Clone, Default, Debug, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Foco {
    pub todo: usize,
    pub doing: usize,
    pub waiting: usize,
    #[serde(deserialize_with = "nulo")]
    pub waiting_by: Vec<Espera>,
}

#[derive(Clone, Copy, Default, Debug, Deserialize)]
#[serde(default)]
pub struct Puntos {
    pub total: f64,
    pub done: f64,
    pub rated: usize,
}

#[derive(Clone, Copy, Default, Debug, Deserialize)]
#[serde(default)]
pub struct Dia {
    pub day: i64,
    pub closed: usize,
    pub remaining: usize,
}

#[derive(Clone, Default, Debug, Deserialize)]
#[serde(default)]
pub struct Parte {
    pub name: String,
    #[serde(flatten)]
    pub n: Cuantas,
}

#[derive(Clone, Default, Debug, Deserialize)]
#[serde(default)]
pub struct Mirar {
    pub key: String,
    pub summary: String,
    pub status: String,
    pub assignee: String,
    pub reason: String, // stalled | unassigned
    pub days: i64,
    pub url: String,
}

#[derive(Clone, Default, Debug, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Sprint {
    pub sprint: Datos,
    pub now: i64,
    pub subtasks: bool,
    pub total: usize, // sin las canceladas
    pub counts: Cuantas,
    pub points: Puntos,
    pub focus: Foco,
    pub unassigned: usize,
    pub closed_week: usize,
    pub closed_before: usize,
    #[serde(deserialize_with = "nulo")]
    pub days: Vec<Dia>,
    #[serde(deserialize_with = "nulo")]
    pub by_person: Vec<Parte>,
    #[serde(deserialize_with = "nulo")]
    pub by_module: Vec<Parte>,
    #[serde(deserialize_with = "nulo")]
    pub watch: Vec<Mirar>,
}

/// El sprint contado en días.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Tiempo {
    pub largo: i64,
    pub pasaron: i64,
    pub quedan: i64,
    pub vencido: i64, // hace cuántos días terminó; 0 si no terminó
    pub pct: i64,
}

/// A qué velocidad se cierra, y cuánta haría falta.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Ritmo {
    pub hoy: usize, // el lugar de hoy, contando desde el primer día
    pub por_dia: f64,
    pub necesario: Option<f64>, // nada si el plazo ya pasó
    pub al_final: usize,        // lo que quedaría sin cerrar si nada cambia
}

impl Cuantas {
    pub fn todas(&self) -> usize {
        self.todo + self.doing + self.done
    }
}

pub fn pct(n: usize, de: usize) -> i64 {
    if de == 0 { 0 } else { (100. * n as f64 / de as f64).round() as i64 }
}

pub fn dias(n: i64) -> String {
    format!("{n} {}", if n == 1 { tr!("día") } else { tr!("días") })
}

/// Un decimal, con coma y solo si hace falta.
pub fn decimal(n: f64) -> String {
    let entero = (n * 10.).round() % 10. == 0.;
    crate::idioma::decimal(n, usize::from(!entero))
}

impl Sprint {
    pub fn sin_cerrar(&self) -> usize {
        self.total.saturating_sub(self.counts.done)
    }

    /// Nada si Jira no tiene las fechas.
    pub fn tiempo(&self) -> Option<Tiempo> {
        let (a, b, ahora) = (self.sprint.start, self.sprint.end, self.now);
        if a == 0 || b <= a {
            return None;
        }
        let para_arriba = |ms: i64| (ms + DIA - 1).div_euclid(DIA).max(0);
        let largo = ((b - a) as f64 / DIA as f64).round().max(1.) as i64;
        Some(Tiempo {
            largo,
            pasaron: (ahora - a).div_euclid(DIA).clamp(0, largo),
            quedan: para_arriba(b - ahora),
            vencido: para_arriba(ahora - b),
            pct: (100. * (ahora - a) as f64 / (b - a) as f64).round().clamp(0., 100.) as i64,
        })
    }

    /// «5 dic». El servidor manda los días desde su medianoche: de ahí sale su huso.
    pub fn fecha(&self, ms: i64) -> String {
        let resto = self.days.first().map_or(0, |d| d.day.rem_euclid(DIA));
        let huso = if resto > DIA / 2 { DIA - resto } else { -resto };
        fecha::dia_mes((ms + huso).div_euclid(DIA))
    }

    /// En una frase, si llega. Lo segundo dice si es para preocuparse.
    pub fn como_va(&self) -> (String, bool) {
        let quedan = self.sin_cerrar();
        if self.total == 0 {
            return (tr!("El sprint no tiene tarjetas.").into(), false);
        }
        if quedan == 0 {
            return (tr!("Todo cerrado.").into(), false);
        }
        let Some(t) = self.tiempo() else {
            return (trf!("Quedan {quedan} sin cerrar.", "{quedan} still open."), false);
        };
        if t.vencido > 0 {
            return (
                trf!(
                    "El sprint venció y quedan {quedan} sin cerrar.",
                    "The sprint is over and {quedan} are still open."
                ),
                true,
            );
        }
        match t.pct - pct(self.counts.done, self.total) {
            d if d > 10 => {
                let por_dia = quedan.div_ceil(t.quedan.max(1) as usize);
                let texto = trf!(
                    "Va por detrás del tiempo: {d} puntos de diferencia. Para llegar hay que cerrar unas {por_dia} por día.",
                    "It's running behind: {d} points off. To make it, about {por_dia} must be closed per day."
                );
                (texto, true)
            }
            d if d < -10 => (tr!("Va más adelantado que el tiempo.").into(), false),
            _ => (tr!("Va al ritmo del tiempo.").into(), false),
        }
    }

    pub fn ritmo(&self) -> Option<Ritmo> {
        let t = self.tiempo()?;
        let hoy = self.days.len().checked_sub(1)?;
        let (quedan, hechas) = (self.sin_cerrar() as f64, self.counts.done as f64);
        let por_dia = hechas / hoy.max(1) as f64;
        let faltan = (t.largo - hoy as i64).max(0) as f64;
        let vencido = t.vencido > 0;
        Some(Ritmo {
            hoy,
            por_dia,
            necesario: (!vencido).then(|| quedan / t.quedan.max(1) as f64),
            al_final: if vencido {
                quedan
            } else {
                (quedan - por_dia * faltan).round().max(0.)
            } as usize,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Diez días, desde la medianoche de Buenos Aires del 1 de diciembre de 2026.
    fn sprint(dia: i64, hechas: usize, total: usize) -> Sprint {
        let a = fecha::dias(2026, 12, 1) * DIA + 3 * 3_600_000;
        Sprint {
            sprint: Datos {
                start: a,
                end: a + 10 * DIA,
                ..Default::default()
            },
            now: a + dia * DIA,
            total,
            counts: Cuantas {
                done: hechas,
                ..Default::default()
            },
            days: (0..=dia)
                .map(|i| Dia {
                    day: a + i * DIA,
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        }
    }

    #[test]
    fn a_mitad_de_camino() {
        let s = sprint(5, 5, 20);
        let t = s.tiempo().unwrap();
        assert_eq!((t.largo, t.pasaron, t.quedan, t.vencido, t.pct), (10, 5, 5, 0, 50));
        let r = s.ritmo().unwrap();
        assert_eq!((r.hoy, r.por_dia, r.necesario, r.al_final), (5, 1., Some(3.), 10));
        let (texto, mal) = s.como_va();
        assert!(mal && texto.contains("25 puntos") && texto.contains("unas 3 por día"), "{texto}");
    }

    #[test]
    fn vencido_no_promete_nada() {
        let s = sprint(12, 5, 20);
        let (t, r) = (s.tiempo().unwrap(), s.ritmo().unwrap());
        assert_eq!((t.quedan, t.vencido, t.pct, t.pasaron), (0, 2, 100, 10));
        assert_eq!((r.necesario, r.al_final), (None, 15));
        assert!(s.como_va().1);
    }

    #[test]
    fn el_primer_dia_no_divide_por_cero() {
        let r = sprint(0, 0, 0).ritmo().unwrap();
        assert_eq!((r.hoy, r.por_dia, r.al_final), (0, 0., 0));
        assert_eq!(pct(0, 0), 0);
    }

    #[test]
    fn sin_fechas_no_hay_ritmo() {
        let s = Sprint {
            total: 3,
            ..Default::default()
        };
        assert!(s.tiempo().is_none() && s.ritmo().is_none());
        assert_eq!(s.como_va(), ("Quedan 3 sin cerrar.".into(), false));
    }

    #[test]
    fn las_fechas_son_las_del_servidor() {
        let s = sprint(1, 0, 1);
        assert_eq!(s.fecha(s.sprint.start), "1 dic");
        assert_eq!(s.fecha(s.sprint.start - 1), "30 nov");
    }

    #[test]
    fn los_decimales_van_con_coma() {
        assert_eq!(
            (decimal(1.25).as_str(), decimal(3.).as_str(), decimal(0.5).as_str()),
            ("1,2", "3", "0,5")
        );
    }

    #[test]
    fn lee_lo_que_manda_el_servidor() {
        let s: Sprint = serde_json::from_str(
            r#"{"sprint":{"id":5,"name":"S"},"closedWeek":3,"days":null,"focus":{"waitingBy":[{"name":"QA","count":2}]},
                "byPerson":[{"name":"Ana","todo":1,"doing":2,"done":3}]}"#,
        )
        .unwrap();
        assert_eq!(
            (s.sprint.id, s.closed_week, s.focus.waiting_by[0].count, s.by_person[0].n.todas()),
            (5, 3, 2, 6)
        );
    }
}
