//! Convierte los eventos numerados del servidor en la conversación que se dibuja. Es puro: no sabe nada de la ventana.
use std::collections::{BTreeSet, HashMap};

use serde::Deserialize;
use serde_json::Value;

/// El JSON de claude más su número. La forma de `dato` la define claude: se lee sin dar nada por seguro.
#[derive(Clone, Deserialize)]
pub struct Evento {
    pub seq: u64,
    pub tipo: String,
    #[serde(default)]
    pub dato: Value,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Bloque {
    Texto(String),
    /// `entrada` es JSON que llega a pedazos: hasta que termina no se puede leer.
    Herramienta {
        id: String,
        nombre: String,
        entrada: String,
    },
    /// Razonamiento y lo que no se conoce. Ocupa su lugar porque claude numera los bloques.
    Otro,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Mensaje {
    pub id: u64,
    pub mio: bool,
    pub bloques: Vec<Bloque>,
    pub imagenes: Vec<String>, // el nombre llega vacío si viene del historial: ahí no se sabe qué archivo era
}

#[derive(Clone, PartialEq, Debug)]
pub struct Salida {
    pub texto: String,
    pub error: bool,
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Resultado {
    pub error: bool,
    pub cortado: bool, // alguien lo paró, desde acá, el celular u otra ventana
}

#[derive(Clone, Default)]
pub struct Estado {
    pub mensajes: Vec<Mensaje>,
    pub salidas: HashMap<String, Salida>,
    pub resultado: Option<Resultado>, // None: hay un turno abierto
    pub ultimo: u64,
    pub duraciones: HashMap<u64, u64>, // en ms, por el mensaje que abrió el turno
    pub usados: u64,                   // tokens que ocupa la conversación
    pub ventana: u64,
}

fn texto(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}

/// Lo que ocupa una respuesta en el contexto: lo que entró, incluido lo cacheado, más lo que salió.
fn ocupados(u: &Value) -> u64 {
    [
        "input_tokens",
        "cache_creation_input_tokens",
        "cache_read_input_tokens",
        "output_tokens",
    ]
    .iter()
    .filter_map(|k| u[k].as_u64())
    .sum()
}

impl Estado {
    pub fn aplicar(&mut self, ev: &Evento) {
        if ev.seq <= self.ultimo {
            return; // al reconectar puede llegar algo repetido
        }
        self.ultimo = ev.seq;
        let d = &ev.dato;
        // Lo que dice un subagente es suyo: ni es parte de esta charla ni ocupa su contexto.
        if d["parent_tool_use_id"].is_string() {
            return;
        }
        match ev.tipo.as_str() {
            "prompt" => {
                self.resultado = None;
                let imagenes = d["imagenes"].as_array().map(|v| v.iter().map(texto).collect()).unwrap_or_default();
                self.mensajes.push(Mensaje {
                    id: ev.seq,
                    mio: true,
                    bloques: vec![Bloque::Texto(texto(&d["texto"]))],
                    imagenes,
                });
            }
            "stream_event" => self.parte(ev.seq, &d["event"]),
            // Con el stream, `assistant` repite entero lo que ya llegó a pedazos: solo sirve por lo que ocupa.
            "assistant" => self.ocupar(&d["message"]["usage"]),
            // En cambio `asistente` es una respuesta sacada del historial: esa sí es el mensaje.
            "asistente" => {
                let bloques: Vec<Bloque> = lista(&d["message"]["content"]).iter().filter_map(del_historial).collect();
                if !bloques.is_empty() {
                    self.responde(ev.seq, bloques);
                }
            }
            "user" => {
                for c in lista(&d["message"]["content"]).iter().filter(|c| c["type"] == "tool_result") {
                    let salida = match &c["content"] {
                        Value::Array(v) => v.iter().map(|x| texto(&x["text"])).collect::<Vec<_>>().join("\n"),
                        otro => texto(otro),
                    };
                    let error = c["is_error"] == true;
                    self.salidas.insert(texto(&c["tool_use_id"]), Salida { texto: salida, error });
                }
            }
            // Otro claude retomó la tarea: si el turno había quedado abierto, no lo va a cerrar nadie.
            "reanudada" if !self.mensajes.is_empty() => {
                self.resultado.get_or_insert_default();
            }
            "result" => {
                let ms = d["duration_ms"].as_u64().unwrap_or(0);
                if let Some(m) = self.mensajes.iter().rev().find(|m| m.mio)
                    && ms > 0
                {
                    self.duraciones.insert(m.id, ms);
                }
                let v = d["modelUsage"].as_object().into_iter().flat_map(|m| m.values());
                if let Some(v) = v.filter_map(|m| m["contextWindow"].as_u64()).max().filter(|v| *v > 0) {
                    self.ventana = v;
                }
                self.resultado = Some(Resultado {
                    error: d["is_error"] == true,
                    // Claude cierra como error un turno que se paró, pero dice por qué terminó.
                    cortado: matches!(d["terminal_reason"].as_str(), Some("aborted_streaming" | "aborted_tools")),
                });
            }
            _ => {}
        }
    }

    fn ocupar(&mut self, uso: &Value) {
        let n = ocupados(uso);
        if n > 0 {
            self.usados = n;
        }
    }

    fn responde(&mut self, id: u64, bloques: Vec<Bloque>) {
        self.mensajes.push(Mensaje {
            id,
            mio: false,
            bloques,
            imagenes: vec![],
        });
    }

    fn parte(&mut self, seq: u64, e: &Value) {
        if e["type"] == "message_start" {
            self.ocupar(&e["message"]["usage"]);
            return self.responde(seq, vec![]);
        }
        let Some(m) = self.mensajes.last_mut().filter(|m| !m.mio) else {
            return;
        };
        if e["type"] == "content_block_start" {
            let b = &e["content_block"];
            m.bloques.push(match b["type"].as_str() {
                Some("text") => Bloque::Texto(texto(&b["text"])),
                Some("tool_use") => Bloque::Herramienta {
                    id: texto(&b["id"]),
                    nombre: texto(&b["name"]),
                    entrada: String::new(),
                },
                _ => Bloque::Otro,
            });
        } else if e["type"] == "content_block_delta" {
            let d = &e["delta"];
            let cual = e["index"].as_u64().and_then(|i| m.bloques.get_mut(i as usize));
            match (cual, d["type"].as_str()) {
                (Some(Bloque::Texto(t)), Some("text_delta")) => t.push_str(d["text"].as_str().unwrap_or_default()),
                (Some(Bloque::Herramienta { entrada, .. }), Some("input_json_delta")) => {
                    entrada.push_str(d["partial_json"].as_str().unwrap_or_default());
                }
                _ => {}
            }
        }
    }

    /// Los mensajes por turno: cada mensaje de la persona abre uno. Son rangos de `mensajes`.
    pub fn turnos(&self) -> Vec<std::ops::Range<usize>> {
        let mut v: Vec<std::ops::Range<usize>> = vec![];
        for (i, m) in self.mensajes.iter().enumerate() {
            match v.last_mut() {
                Some(u) if !m.mio => u.end = i + 1,
                _ => v.push(i..i + 1),
            }
        }
        v
    }
}

fn lista(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], |v| v)
}

fn del_historial(c: &Value) -> Option<Bloque> {
    match c["type"].as_str()? {
        "text" => Some(Bloque::Texto(texto(&c["text"]))),
        "tool_use" => Some(Bloque::Herramienta {
            id: texto(&c["id"]),
            nombre: texto(&c["name"]),
            entrada: c["input"].to_string(),
        }),
        _ => None,
    }
}

impl Mensaje {
    pub fn texto(&self) -> String {
        let v: Vec<&str> = self
            .bloques
            .iter()
            .filter_map(|b| match b {
                Bloque::Texto(t) if !t.trim().is_empty() => Some(t.as_str()),
                _ => None,
            })
            .collect();
        v.join("\n\n")
    }

    /// Mensajes que claude guarda como de la persona, pero que no escribió nadie. Se reconocen por cómo empiezan.
    pub fn interno(&self) -> Option<&'static str> {
        let Some(Bloque::Texto(t)) = self.bloques.first().filter(|_| self.mio) else {
            return None;
        };
        let t = t.trim_start();
        let compactado = [
            "<artifact-content-authored-by-others/>",
            "This session is being continued from a previous conversation",
        ];
        if compactado.iter().any(|p| t.starts_with(p)) {
            Some(tr!("Contexto compactado"))
        } else if t.starts_with("[Request interrupted by user") {
            Some(tr!("Se cortó el turno"))
        } else {
            t.starts_with("<task-notification>")
                .then_some(tr!("Aviso de tarea en segundo plano"))
        }
    }
}

/// «trabajó 4 min · editó 2 archivos · 3 comandos · 5 lecturas». Lo que es cero no se nombra.
pub fn resumen(mensajes: &[Mensaje], ms: Option<u64>) -> String {
    let (mut archivos, mut comandos, mut lecturas) = (BTreeSet::new(), 0, 0);
    for b in mensajes.iter().flat_map(|m| &m.bloques) {
        let Bloque::Herramienta { id, nombre, entrada } = b else { continue };
        match nombre.as_str() {
            "Bash" => comandos += 1,
            "Read" | "Glob" | "Grep" | "LS" => lecturas += 1,
            "Edit" | "Write" | "MultiEdit" | "NotebookEdit" => {
                let e: Value = serde_json::from_str(entrada).unwrap_or_default();
                let ruta = e["file_path"].as_str().or(e["notebook_path"].as_str());
                archivos.insert(ruta.unwrap_or(id).to_string()); // un archivo editado varias veces cuenta una
            }
            _ => {}
        }
    }
    let cuantos = |n: usize, uno: &str, varios: &str| (n > 0).then(|| format!("{n} {}", if n == 1 { uno } else { varios }));
    let duro = ms.map(|ms| {
        if ms < 60_000 {
            trf!("trabajó {} s", "worked {} s", ((ms + 500) / 1000).max(1))
        } else {
            trf!("trabajó {} min", "worked {} min", (ms + 30_000) / 60_000)
        }
    });
    let edito = cuantos(archivos.len(), tr!("archivo", "file"), tr!("archivos", "files")).map(|t| trf!("editó {t}", "edited {t}"));
    let partes = [
        duro,
        edito,
        cuantos(comandos, tr!("comando", "command"), tr!("comandos", "commands")),
        cuantos(lecturas, tr!("lectura"), tr!("lecturas")),
    ];
    partes.into_iter().flatten().collect::<Vec<_>>().join(" · ")
}

/// Las reglas que claude propone guardar en el proyecto, escritas como en settings.json.
pub fn reglas_de_proyecto(sugerencias: &Value) -> Vec<String> {
    let del_proyecto = |s: &&Value| s["destination"] == "localSettings" && s["type"] == "addRules";
    lista(sugerencias)
        .iter()
        .filter(del_proyecto)
        .flat_map(|s| lista(&s["rules"]))
        .filter_map(|r| {
            let h = r["toolName"].as_str()?;
            Some(r["ruleContent"].as_str().map_or(h.to_string(), |c| format!("{h}({c})")))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Los mismos eventos reales con los que se prueba la vista web.
    fn reales() -> Vec<Evento> {
        include_str!("../../../web/chat/src/fixtures/eventos.ndjson")
            .lines()
            .enumerate()
            .map(|(i, l)| {
                let dato: Value = serde_json::from_str(l).unwrap();
                ev(i as u64 + 1, dato["type"].as_str().unwrap(), dato.clone())
            })
            .collect()
    }
    fn ev(seq: u64, tipo: &str, dato: Value) -> Evento {
        Evento {
            seq,
            tipo: tipo.into(),
            dato,
        }
    }
    fn con(evs: &[Evento]) -> Estado {
        let mut e = Estado::default();
        evs.iter().for_each(|x| e.aplicar(x));
        e
    }

    #[test]
    fn arma_la_respuesta_con_los_pedazos_reales_y_no_repite_al_reconectar() {
        let r = reales();
        let e = con(&r);
        let largo: usize = e.mensajes.iter().map(|m| m.texto().len()).sum();
        assert!(largo > 100 && e.resultado.is_some() && e.usados > 0);
        assert_eq!(e.ultimo, r.len() as u64);
        let doble: Vec<Evento> = r.iter().chain(&r).cloned().collect();
        assert_eq!(con(&doble).mensajes, e.mensajes);
        // La herramienta leyó bien su entrada y encontró su salida.
        let h = e.mensajes.iter().flat_map(|m| &m.bloques).find_map(|b| match b {
            Bloque::Herramienta { id, nombre, entrada } => Some((id, nombre, entrada)),
            _ => None,
        });
        let (id, nombre, entrada) = h.unwrap();
        let entrada: Value = serde_json::from_str(entrada).unwrap();
        assert!(nombre == "Read" && entrada["file_path"].is_string() && e.salidas.contains_key(id));
    }

    #[test]
    fn el_historial_y_el_stream_no_se_pisan() {
        let msj = json!({"message": {"content": [{"type": "text", "text": "hola"}], "usage": {"input_tokens": 7}}});
        let e = con(&[
            ev(1, "prompt", json!({"texto": "a"})),
            ev(2, "asistente", msj.clone()),
            ev(3, "assistant", msj),
        ]);
        assert_eq!((e.mensajes.len(), e.usados), (2, 7));
    }

    #[test]
    fn lo_de_un_subagente_no_entra_en_la_charla() {
        let start = json!({"parent_tool_use_id": "t1", "event": {"type": "message_start", "message": {"usage": {"input_tokens": 9}}}});
        let e = con(&[ev(1, "prompt", json!({"texto": "a"})), ev(2, "stream_event", start)]);
        assert_eq!((e.mensajes.len(), e.usados, e.ultimo), (1, 0, 2));
    }

    #[test]
    fn parte_por_turnos_y_resume_lo_que_hizo() {
        let usa = |n: &str, i: Value| json!({"type": "tool_use", "id": n, "name": n, "input": i});
        let hizo = json!({"message": {"content": [
            usa("Edit", json!({"file_path": "a"})), usa("Edit", json!({"file_path": "a"})), usa("Write", json!({"file_path": "b"})),
            usa("Bash", json!({})), usa("Read", json!({})), usa("Grep", json!({}))]}});
        let e = con(&[
            ev(1, "prompt", json!({"texto": "uno"})),
            ev(2, "asistente", hizo),
            ev(
                3,
                "result",
                json!({"duration_ms": 240000, "modelUsage": {"x": {"contextWindow": 200000}}}),
            ),
            ev(4, "prompt", json!({"texto": "dos"})),
        ]);
        assert_eq!(e.turnos(), [0..2, 2..3]);
        assert!(e.resultado.is_none() && e.ventana == 200_000);
        let r = resumen(&e.mensajes[0..2], e.duraciones.get(&1).copied());
        assert_eq!(r, "trabajó 4 min · editó 2 archivos · 1 comando · 2 lecturas");
    }

    #[test]
    fn reconoce_lo_que_no_escribio_la_persona() {
        let interno = |t: &str| con(&[ev(1, "prompt", json!({ "texto": t }))]).mensajes[0].interno();
        assert_eq!(interno("<task-notification>\n<task-id>b1"), Some("Aviso de tarea en segundo plano"));
        assert_eq!(
            interno("This session is being continued from a previous conversation that ran out"),
            Some("Contexto compactado")
        );
        assert_eq!(interno("[Request interrupted by user for tool use]"), Some("Se cortó el turno"));
        assert_eq!(interno("qué es un <task-notification>?"), None);
    }

    #[test]
    fn un_turno_cortado_no_es_un_error() {
        let fin = |por: &str| {
            let dato = json!({"is_error": true, "terminal_reason": por});
            con(&[ev(1, "prompt", json!({"texto": "a"})), ev(2, "result", dato)])
                .resultado
                .unwrap()
        };
        assert!(fin("aborted_tools").cortado && fin("aborted_streaming").cortado);
        assert!(fin("api_error").error && !fin("api_error").cortado);
    }

    #[test]
    fn solo_ofrece_las_reglas_del_proyecto() {
        let s = json!([
            {"type": "addRules", "rules": [{"toolName": "Bash", "ruleContent": "mkdir x"}], "destination": "localSettings"},
            {"type": "setMode", "mode": "acceptEdits", "destination": "session"}]);
        assert_eq!(reglas_de_proyecto(&s), ["Bash(mkdir x)"]);
        assert!(reglas_de_proyecto(&Value::Null).is_empty());
    }
}
