//! Cliente del servidor local de Claude Manager: el mismo HTTP y los mismos WebSocket que usa la ventana actual.
use std::{
    path::{Path, PathBuf},
    sync::{Arc, PoisonError, RwLock},
};

use anyhow::{Context, Result, bail};
use async_tungstenite::tungstenite::{client::IntoClientRequest, handshake::client::Request};
use serde::{
    Deserialize, Deserializer,
    de::{DeserializeOwned, IgnoredAny},
};
use serde_json::{Value, json};
use ureq::{Body, http::Response};

const COOKIE: &str = "cpm3";
const TOPE: u64 = 256 << 20;

#[derive(Clone)]
pub struct Servidor {
    /// Por dónde se entra: el puerto del servidor o, con otra PC, la punta de acá del túnel.
    pub entrada: u16,
    puerto: u16, // el del servidor: solo contesta si lo nombran con ese
    clave: Arc<RwLock<String>>,
    agente: ureq::Agent,
}

impl Servidor {
    /// Lee la clave de `<runtime>/token`. La clave no se imprime ni se registra nunca.
    pub fn abrir(puerto: u16, runtime: Option<PathBuf>) -> Result<Self> {
        let dir = match runtime {
            Some(d) => d,
            None => buscar_runtime(puerto).with_context(|| {
                trf!(
                    "No encontré un Claude Manager corriendo en el puerto {puerto}. Abrilo o indicá su carpeta con --runtime.",
                    "No Claude Manager found running on port {puerto}. Open it or give its folder with --runtime."
                )
            })?,
        };
        let clave = std::fs::read_to_string(dir.join("token"))
            .with_context(|| trf!("No pude leer la clave en {}", "Couldn't read the key in {}", dir.display()))?;
        let clave = clave.trim();
        if clave.is_empty() {
            bail!(trf!("La clave de {} está vacía", "The key in {} is empty", dir.display()));
        }
        Ok(Self::con_clave(puerto, puerto, clave))
    }

    pub fn con_clave(entrada: u16, puerto: u16, clave: &str) -> Self {
        Self {
            entrada,
            puerto,
            clave: Arc::new(RwLock::new(clave.into())),
            // Los errores se leen acá: el servidor explica el motivo en el cuerpo y ureq solo mostraría el número.
            agente: ureq::Agent::config_builder().http_status_as_error(false).build().into(),
        }
    }

    /// La otra PC puede haber cambiado de clave mientras la conexión estaba cortada.
    pub fn renovar(&self, clave: String) {
        // Se cambia entera de una vez: nunca queda a medias, aunque otro hilo se haya caído.
        *self.clave.write().unwrap_or_else(PoisonError::into_inner) = clave;
    }

    fn url(&self, ruta: &str) -> String {
        format!("http://127.0.0.1:{}{ruta}", self.entrada)
    }

    fn host(&self) -> String {
        format!("127.0.0.1:{}", self.puerto)
    }

    fn origen(&self) -> String {
        format!("http://{}", self.host())
    }

    fn cookie(&self) -> String {
        format!("{COOKIE}={}", self.clave.read().unwrap_or_else(PoisonError::into_inner))
    }

    /// Bloquea: llamarla siempre desde un hilo de fondo.
    pub fn leer<T: DeserializeOwned>(&self, ruta: &str) -> Result<T> {
        self.leer_con(ruta, &[])
    }

    /// Bloquea, como `leer`. Los parámetros se codifican solos.
    pub fn leer_con<T: DeserializeOwned>(&self, ruta: &str, parametros: &[(&str, &str)]) -> Result<T> {
        let r = self
            .agente
            .get(self.url(ruta))
            .query_pairs(parametros.iter().copied())
            .header("Host", self.host())
            .header("Cookie", self.cookie())
            .header("Cm-Idioma", crate::idioma::codigo())
            .call()?;
        // Una conversación larga pasa los 10 MB que ureq pone de tope. El servidor es de esta máquina: no hace falta cuidarse de él.
        Ok(revisar(r)?.body_mut().with_config().limit(TOPE).read_json()?)
    }

    /// Bloquea. Los bytes tal cual: una imagen, un archivo de texto o un diff.
    pub fn bajar(&self, ruta: &str, parametros: &[(&str, &str)]) -> Result<Vec<u8>> {
        let r = self
            .agente
            .get(self.url(ruta))
            .query_pairs(parametros.iter().copied())
            .header("Host", self.host())
            .header("Cookie", self.cookie())
            .header("Cm-Idioma", crate::idioma::codigo())
            .call()?;
        Ok(revisar(r)?.body_mut().with_config().limit(TOPE).read_to_vec()?)
    }

    /// Bloquea. Manda bytes con su tipo y devuelve lo que contesta el servidor.
    pub fn subir<T: DeserializeOwned>(&self, ruta: &str, tipo: &str, bytes: &[u8]) -> Result<T> {
        let r = self
            .agente
            .post(self.url(ruta))
            .header("Host", self.host())
            .header("Cookie", self.cookie())
            .header("Cm-Idioma", crate::idioma::codigo())
            .header("Origin", self.origen())
            .header("Content-Type", tipo)
            .send(bytes)?;
        Ok(revisar(r)?.body_mut().read_json()?)
    }

    /// Bloquea: llamarla siempre desde un hilo de fondo.
    pub fn enviar(&self, metodo: &str, ruta: &str, cuerpo: Value) -> Result<()> {
        self.mandar(metodo, ruta, cuerpo).map(drop)
    }

    /// Como `enviar`, pero devuelve lo que contesta el servidor.
    pub fn pedir<T: DeserializeOwned>(&self, metodo: &str, ruta: &str, cuerpo: Value) -> Result<T> {
        Ok(self.mandar(metodo, ruta, cuerpo)?.body_mut().read_json()?)
    }

    /// Bloquea. Devuelve lo que contesta el servidor, o Null si no dice nada.
    pub fn borrar(&self, ruta: &str) -> Result<Value> {
        let r = self
            .agente
            .delete(self.url(ruta))
            .header("Host", self.host())
            .header("Cookie", self.cookie())
            .header("Cm-Idioma", crate::idioma::codigo())
            .header("Origin", self.origen())
            .call()?;
        let texto = revisar(r)?.body_mut().read_to_string()?;
        Ok(serde_json::from_str(&texto).unwrap_or_default())
    }

    fn mandar(&self, metodo: &str, ruta: &str, cuerpo: Value) -> Result<Response<Body>> {
        let url = self.url(ruta);
        let pedido = match metodo {
            "POST" => self.agente.post(url),
            "PATCH" => self.agente.patch(url),
            "PUT" => self.agente.put(url),
            otro => bail!("método sin usar: {otro}"),
        };
        let r = pedido
            .header("Host", self.host())
            .header("Cookie", self.cookie())
            .header("Cm-Idioma", crate::idioma::codigo())
            .header("Origin", self.origen())
            .send_json(cuerpo)?;
        revisar(r)
    }

    pub fn pedido_ws(&self, ruta: &str) -> Result<Request> {
        let mut p = format!("ws://{}{ruta}", self.host()).into_client_request()?;
        p.headers_mut().insert("Cookie", self.cookie().parse()?);
        p.headers_mut().insert("Origin", self.origen().parse()?);
        Ok(p)
    }
}

/// Go manda `null` por una lista vacía, y para serde eso no es una lista.
pub fn nulo<'de, D: Deserializer<'de>, T: Default + Deserialize<'de>>(d: D) -> Result<T, D::Error> {
    Ok(Option::deserialize(d)?.unwrap_or_default())
}

/// Para poner un texto cualquiera dentro de una ruta.
pub fn codificar(t: &str) -> String {
    let pasa = |b: u8| b.is_ascii_alphanumeric() || b"-_.~".contains(&b);
    t.bytes()
        .map(|b| if pasa(b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}

fn revisar(mut r: Response<Body>) -> Result<Response<Body>> {
    if r.status().is_success() {
        return Ok(r);
    }
    let motivo = r.body_mut().read_to_string().unwrap_or_default();
    match motivo.trim() {
        "" => bail!(trf!("el servidor contestó {}", "the server answered {}", r.status())),
        m => bail!("{m}"),
    }
}

/// El servidor guarda su estado en `.runtime-<puerto>`, junto a su binario: se busca el proceso y se mira al lado.
/// Fuera de Linux no hay /proc: ahí se espera que esta ventana esté instalada junto al servidor, y si no hay que pasar --runtime.
fn buscar_runtime(puerto: u16) -> Option<PathBuf> {
    let nombre = format!(".runtime-{puerto}");
    let yo = std::env::current_exe().ok();
    if !cfg!(target_os = "linux") {
        let dir = yo?.parent()?.join(nombre);
        return dir.join("token").is_file().then_some(dir);
    }
    for p in std::fs::read_dir("/proc").ok()?.flatten() {
        let Ok(exe) = std::fs::read_link(p.path().join("exe")) else {
            continue;
        };
        // Tras recompilar con el servicio andando, el nombre termina en " (deleted)".
        let es_manager = exe
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.starts_with("claude-manager"));
        // Esta ventana también se llama así: instalada junto a la carpeta de otra instalación, tomaría una clave que no es la del servidor.
        if !es_manager || Some(&exe) == yo.as_ref() {
            continue;
        }
        let dir = exe.parent().unwrap_or(Path::new("/")).join(&nombre);
        if dir.join("token").is_file() {
            return Some(dir);
        }
    }
    None
}

/// Sin los workers del orquestador: pesan cientos de KB, se pide con cada cambio y esta ventana no los muestra.
pub const ESTADO: &str = "/api/state?lite=1";

#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct Estado {
    pub workspaces: Vec<Workspace>,
    pub sessions: Vec<Sesion>,
    pub tasks: Vec<Tarea>,
}

#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct Workspace {
    pub id: String,
    pub name: String,
    pub color: String,
    pub collapsed: bool,
    pub notes: String,
    pub order: i64,
}

#[derive(Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Tarea {
    pub id: String,
    pub workspace: String,
    pub text: String,
    pub done: bool,
}

#[derive(Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Sesion {
    pub id: String,
    pub workspace: String,
    pub name: String,
    pub profile: String,
    pub cwd: String,
    pub kind: String,
    pub mode: String,
    pub state: String,
    pub detail: String,
    pub active_at: i64, // la última vez que claude hizo algo
    pub order: i64,
    pub runtime: String,
    pub fullscreen: bool,
    pub alive: bool,
    pub tag: String, // id corto, solo si otra del mismo workspace se llama igual
    pub wait: String,
    pub skip_permissions: bool,
    pub perm_mode: String,
    pub model: String, // el elegido para la sesión; vacío = el de la cuenta
    pub effort: String,
    pub claude_session: String,
    pub git: Option<Git>,
    pub status: Option<Linea>,
    pub jira: Option<Tarjeta>,
    pub worktree: Option<IgnoredAny>,
    pub orchestrator: Option<IgnoredAny>,
    pub agents: Vec<Agente>,
    pub background: Vec<IgnoredAny>,
}

/// Un subagente en marcha.
#[derive(Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Agente {
    #[serde(rename = "type")]
    pub tipo: String,
}

impl Sesion {
    /// Trabajando, terminada sin mirar o esperando a la persona: lo que hay que tener a mano.
    pub fn activa(&self) -> bool {
        ["working", "done", "attention"].contains(&self.state.as_str())
    }

    /// Se muestra como chat y no como terminal.
    pub fn en_chat(&self) -> bool {
        self.kind == "claude" && self.mode == "chat"
    }

    pub fn titulo(&self) -> String {
        if self.tag.is_empty() {
            self.name.clone()
        } else {
            format!("{} · {}", self.name, self.tag)
        }
    }
}

/// Lo que informa la statusline de claude.
#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct Linea {
    pub model: String,
    pub context: Option<f32>,
}

/// La tarjeta de Jira de una sesión. La clave sola no alcanza: dos cuentas pueden tener la misma.
#[derive(Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Tarjeta {
    pub account: String,
    pub key: String,
}

/// Un permiso que claude está esperando. Es el mismo que ve el celular: se contesta desde cualquiera de los dos.
#[derive(Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Permiso {
    pub id: String,
    pub sid: String,
    pub tool: String,
    pub input: Value,
    pub project: Value, // reglas que claude propone guardar en el proyecto
}

/// Dónde está en esta máquina un archivo que nombró claude. Con varios que se llaman igual, `candidates` los trae a todos.
#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct Resuelta {
    pub path: String,
    pub exists: bool,
    pub dir: bool,
    pub candidates: Vec<Resuelta>,
}

/// Lo que se perdería al borrar el worktree de una sesión.
#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct Pendiente {
    pub exists: bool,
    pub branch: String,
    pub dirty: usize,
    pub unpushed: usize,
    pub pending: bool,
}

#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct Uso {
    pub five_hour: Option<Limite>,
    pub seven_day: Option<Limite>,
    pub at: f64, // segundos Unix de la última respuesta que lo informó
}

#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct Limite {
    pub pct: f32,
    resets_at: Value, // lo pasa claude tal cual: casi siempre segundos Unix, a veces falta
}

impl Limite {
    pub fn renueva(&self) -> Option<f64> {
        self.resets_at.as_f64()
    }
}

#[derive(Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Recursos {
    pub supported: bool,
    pub sessions: Vec<Gasto>,
    pub total_mb: f32,
    pub manager_mb: f32,
    pub free_mb: f32,
    pub limit_mb: f32, // desde cuánto se avisa; 0 si no se avisa
    pub whisper: Whisper,
}

/// El modelo que transcribe el dictado: ocupa memoria solo mientras está cargado.
#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct Whisper {
    pub loaded: bool,
    pub mb: f32,
}

#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct Gasto {
    pub id: String,
    pub name: String,
    pub mb: f32,
    pub cpu: f32,
    pub procs: usize,
    pub mcp: usize,
    pub hist: Vec<f32>, // MB de la última hora, uno por minuto
    pub high: bool,     // pasó el tope y todavía no bajó
}

#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct Git {
    pub root: String,
    pub name: String,
    pub branch: String,
    pub worktree: bool,
}

#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct Cuenta {
    pub name: String,
    pub label: String,
    pub color: String,
    extra: String,
    implicit: String,
}

impl Cuenta {
    /// El que se ve: la etiqueta, si tiene.
    pub fn nombre(&self) -> &str {
        if self.label.is_empty() { &self.name } else { &self.label }
    }

    /// Las que vienen del archivo de cuentas se editan a mano: el servidor solo quita las agregadas desde la ventana.
    pub fn se_puede_quitar(&self) -> bool {
        self.extra == "1"
    }

    /// Nadie la declaró: es la que Claude Code ya usaba en la PC.
    pub fn es_la_de_siempre(&self) -> bool {
        self.implicit == "1"
    }
}

/// Con quién inició sesión una cuenta.
#[derive(Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Plan {
    pub plan: String,
    pub email: String,
    pub logged_in: bool,
}

#[derive(Clone, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Ajustes {
    pub theme: String,
    pub term_theme: String,
    pub accent: String,
    pub font_family: String,
    pub font_size: f32,
    pub scrollback: usize,
    pub cursor_style: String,
    pub cursor_blink: bool,
    pub ui_zoom: u32,
    pub lang: String, // «es», «en», o nada para seguir al sistema
    pub default_cwd: String,
    pub alerts: Alertas,
}

/// De qué enterarse. Vale para la ventana, el escritorio y el celular.
#[derive(Clone, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Alertas {
    pub on_done: bool,
    pub on_attention: bool,
    pub on_error: bool,
}

impl Default for Alertas {
    fn default() -> Self {
        Self {
            on_done: true,
            on_attention: true,
            on_error: true,
        }
    }
}

impl Ajustes {
    /// Entre lo que acepta el servidor. Uno viejo puede no tenerlo o mandar 0.
    pub fn zoom(&self) -> f32 {
        if self.ui_zoom == 0 {
            1.
        } else {
            self.ui_zoom.clamp(70, 150) as f32 / 100.
        }
    }

    /// Solo lo que cambió desde `antes`. Mandar todo pisaría lo que se haya cambiado desde otra ventana.
    pub fn cambios(&self, antes: &Self) -> Value {
        // Los enteros van como enteros: el servidor no acepta 14.0.
        let campos = |a: &Self| {
            [
                ("theme", json!(a.theme)),
                ("termTheme", json!(a.term_theme)),
                ("accent", json!(a.accent)),
                ("fontFamily", json!(a.font_family)),
                ("fontSize", json!(a.font_size as i64)),
                ("scrollback", json!(a.scrollback)),
                ("cursorStyle", json!(a.cursor_style)),
                ("cursorBlink", json!(a.cursor_blink)),
                ("uiZoom", json!(a.ui_zoom)),
                ("lang", json!(a.lang)),
            ]
        };
        let distintos = campos(self).into_iter().zip(campos(antes)).filter(|(n, a)| n != a);
        distintos
            .map(|((k, v), _)| (k.to_string(), v))
            .collect::<serde_json::Map<_, _>>()
            .into()
    }
}

impl Default for Ajustes {
    fn default() -> Self {
        Self {
            theme: "dark".into(),
            term_theme: String::new(),
            accent: String::new(),
            font_family: "jetbrains".into(),
            font_size: 14.,
            scrollback: 8000,
            cursor_style: "block".into(),
            cursor_blink: true,
            ui_zoom: 100,
            lang: String::new(),
            default_cwd: String::new(),
            alerts: Alertas::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn se_guarda_solo_lo_que_cambio() {
        let antes = Ajustes::default();
        let ahora = Ajustes {
            font_size: 16.,
            theme: "nord".into(),
            ..antes.clone()
        };
        assert_eq!(ahora.cambios(&antes), json!({"fontSize": 16, "theme": "nord"}));
        assert_eq!(antes.cambios(&antes), json!({}));
    }

    /// Por el túnel se entra por un puerto y se nombra otro. Un Host repetido el servidor lo rechaza.
    #[test]
    fn nombra_al_servidor_por_el_puerto_que_tiene_aunque_entre_por_otro() {
        use std::io::{Read, Write};
        let oye = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let s = Servidor::con_clave(oye.local_addr().unwrap().port(), 8790, "clave-de-prueba");
        let atiende = std::thread::spawn(move || {
            let mut pedidos = vec![];
            for _ in 0..2 {
                let (mut c, _) = oye.accept().unwrap();
                let mut b = [0; 4096];
                let n = c.read(&mut b).unwrap();
                pedidos.push(String::from_utf8_lossy(&b[..n]).to_lowercase());
                c.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}")
                    .unwrap();
                // El cuerpo puede llegar después: cerrar sin leerlo es, para Windows, cortar la conexión.
                c.shutdown(std::net::Shutdown::Write).unwrap();
                let _ = c.read_to_end(&mut vec![]);
            }
            pedidos
        });
        s.leer::<Value>("/a").unwrap();
        s.enviar("POST", "/b", Value::Null).unwrap();
        for p in atiende.join().unwrap() {
            let hosts: Vec<&str> = p.lines().filter(|l| l.starts_with("host:")).collect();
            assert_eq!(hosts, ["host: 127.0.0.1:8790"]);
            assert!(!p.contains("origin:") || p.contains("origin: http://127.0.0.1:8790"));
        }
        assert_eq!(s.pedido_ws("/ws").unwrap().headers()["host"], "127.0.0.1:8790");
    }

    #[test]
    fn codifica_lo_que_va_en_una_ruta() {
        assert_eq!(codificar("PC de Añá/1"), "PC%20de%20A%C3%B1%C3%A1%2F1");
    }

    /// Un campo mal leído haría fallar el estado entero, y sin estado la ventana no abre.
    #[test]
    fn lee_una_sesion_con_todo() {
        let e: Estado = serde_json::from_str(
            r#"{"boot":"x","workspaces":[{"id":"w","name":"W","color":"red","order":1,"notes":""}],"sessions":[
            {"id":"a","name":"x","tag":"a1","state":"attention","wait":"input","skipPermissions":true,"claudeSession":"c","alive":true,
             "status":{"model":"Opus","context":17,"cache":{"tokens":1}},"jira":{"key":"P-1","account":"z"},
             "git":{"root":"/r","name":"r","branch":"b","worktree":true},"worktree":{"root":"/r","path":"/p","branch":"b","base":"0"},
             "orchestrator":{"maxWorkers":3},"agents":[{"id":"1","since":1}],"background":[{"id":"2","since":1}]},
            {"id":"b","state":"idle"}]}"#,
        )
        .unwrap();
        let s = &e.sessions[0];
        assert!(s.activa() && s.skip_permissions && s.worktree.is_some() && s.orchestrator.is_some());
        assert_eq!((s.titulo().as_str(), s.agents.len()), ("x · a1", 1));
        assert!(!e.sessions[1].activa());
    }
}
