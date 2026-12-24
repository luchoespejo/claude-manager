//! Trabajar en el Claude Manager de otra PC, por SSH. Cada PC tiene su propia ventana, en su propio proceso: `--remoto NOMBRE`.
//! La clave de esa PC se lee en cada conexión y vive solo en memoria: no se guarda, ni va en argumentos, ni se registra.
//! Usa el `ssh` del sistema, con las claves y los alias que ya tenga la persona.
use std::{
    fs::File,
    io::{BufRead, BufReader, Read},
    process::{Child, ChildStdin, Command, Stdio},
    sync::{OnceLock, mpsc},
    time::{Duration, Instant},
};

use anyhow::{Context, Result, bail};
use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use serde::{Deserialize, Serialize, de::IgnoredAny};

use crate::{api::Servidor, sistema};

const ESPERA: Duration = Duration::from_secs(25);
const MARCA: &str = "cm-casa:"; // un .bashrc que imprime cosas no tiene que confundirse con la respuesta

#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Pc {
    pub name: String,
    pub ssh: String,
    pub port: u16,
    pub runtime: String,
}

impl Pc {
    /// Lo que se escribe acá llega a la línea de comandos de ssh y al shell de la otra PC: son las mismas listas cerradas de
    /// letras que usa el servidor al guardarla (internal/remoto), otra vez porque el archivo se puede editar a mano.
    fn revisar(&self) -> Result<()> {
        let todas = |t: &str, tope: usize, otras: &str| {
            (1..=tope).contains(&t.len()) && t.chars().all(|c| c.is_ascii_alphanumeric() || otras.contains(c))
        };
        if !todas(&self.ssh, 100, "._@:-") || !self.ssh.starts_with(|c: char| c.is_ascii_alphanumeric()) {
            bail!(trf!(
                "el destino SSH de {} no es válido",
                "the SSH destination of {} isn't valid",
                self.name
            ));
        }
        if !todas(&self.runtime, 300, "._/~+-") {
            bail!(trf!(
                "la carpeta de estado de {} no es válida",
                "the state folder of {} isn't valid",
                self.name
            ));
        }
        Ok(())
    }
}

/// La PC con la que trabaja esta ventana, si no es la propia.
pub struct Otra {
    pub nombre: String,
    pub ssh: String,
    pub casa: String,
}
static OTRA: OnceLock<Otra> = OnceLock::new();

pub fn otra() -> Option<&'static Otra> {
    OTRA.get()
}

/// Un texto cualquiera como un solo argumento para el shell de la otra PC.
fn entre_comillas(t: &str) -> String {
    format!("'{}'", t.replace('\'', r"'\''"))
}

impl Otra {
    /// Los argumentos de `ssh` para una terminal parada en esa carpeta.
    pub fn terminal(&self, carpeta: &str) -> Vec<String> {
        let orden = format!("cd -- {} && exec \"$SHELL\" -l", entre_comillas(carpeta));
        ["-t", "--", &self.ssh, &orden].map(String::from).into()
    }
}

/// La lista la guarda el servidor de esta máquina; se lee directo para que la ventana no lo necesite andando.
fn buscar(nombre: &str) -> Result<Pc> {
    let archivo = sistema::configuracion()
        .context(tr!("no encuentro la carpeta de configuración"))?
        .join("remotos.json");
    let b = std::fs::read(&archivo).with_context(|| trf!("no pude leer {}", "couldn't read {}", archivo.display()))?;
    let pcs: Vec<Pc> = serde_json::from_slice(&b)?;
    let pc = pcs.into_iter().find(|p| p.name == nombre);
    let pc = pc.with_context(|| trf!("no hay ninguna PC llamada «{nombre}»", "there's no PC called “{nombre}”"))?;
    pc.revisar()?;
    Ok(pc)
}

struct Lazo {
    ssh: Child,
    /// Mientras esté abierta, el otro lado sigue. Al morir esta ventana, como sea que muera, se cierra sola y se lleva al túnel.
    _vida: ChildStdin,
    casa: String,
    clave: String,
}

fn ssh() -> Command {
    let mut c = sistema::orden("ssh");
    // Sin preguntas: si hace falta una contraseña falla, no se queda esperando donde nadie la ve.
    c.args(["-T", "-o", "BatchMode=yes", "-o", "ConnectTimeout=10"])
        .args(["-o", "StrictHostKeyChecking=accept-new", "-o", "ServerAliveInterval=15"])
        // Con una conexión compartida esto quedaría en otro proceso, que sobrevive a esta ventana.
        .args(["-o", "ControlMaster=no", "-o", "ControlPath=none"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped());
    c
}

/// Avisa por cada texto que se copia allá, en una línea en hexadecimal. Lo que un gestor de contraseñas marca como delicado no sale de
/// esa PC: va una línea vacía. Termina cuando se cierra la entrada, así no queda nadie mirando el portapapeles después de irse.
const MIRAR: &str = r#"export XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}"
if [ -z "$WAYLAND_DISPLAY" ]; then
  for s in "$XDG_RUNTIME_DIR"/wayland-*; do [ -S "$s" ] && export WAYLAND_DISPLAY="${s##*/}" && break; done
fi
command -v wl-paste >/dev/null && [ -n "$WAYLAND_DISPLAY" ] || { echo no; exit 0; }
wl-paste --type text --watch sh -c 'if [ "${CLIPBOARD_STATE:-data}" = data ]; then head -c 1000000 | od -An -v -tx1 | tr -d " \n"; fi; echo' &
p=$!; trap 'kill $p 2>/dev/null' EXIT; cat >/dev/null"#;

fn de_hexa(l: &str) -> Option<String> {
    let l = l.as_bytes();
    let b: Option<Vec<u8>> = l
        .chunks(2)
        .map(|p| u8::from_str_radix(std::str::from_utf8(p).ok()?, 16).ok())
        .collect();
    String::from_utf8(b?).ok().filter(|t| !t.is_empty())
}

/// Claude copia en la PC donde corre. Mientras esta ventana esté abierta, eso aparece también en el portapapeles de acá.
/// Va en un solo sentido: lo que se copia de este lado no se manda. Las dos PCs tienen que ser Linux con Wayland; si no, no hace nada.
fn compartir_portapapeles(destino: String) {
    loop {
        let hijo = ssh()
            .stderr(Stdio::null())
            .args(["--", &destino, &format!("sh -c {}", entre_comillas(MIRAR))])
            .spawn();
        let Ok(mut hijo) = hijo else { return };
        let _vida = hijo.stdin.take();
        if let Some(sale) = hijo.stdout.take() {
            // El primero es lo que ya estaba copiado allá: traerlo pisaría lo que haya acá.
            for (i, l) in BufReader::new(sale).lines().map_while(Result::ok).enumerate() {
                if l == "no" {
                    hijo.wait().ok();
                    return;
                }
                if i > 0
                    && let Some(t) = de_hexa(&l)
                    && !crate::portapapeles::poner(t)
                {
                    hijo.kill().ok();
                    hijo.wait().ok();
                    return;
                }
            }
        }
        hijo.wait().ok();
        std::thread::sleep(Duration::from_secs(10));
    }
}

/// Una sola conexión para las dos cosas: trae la clave y deja el túnel puesto.
fn tender(pc: &Pc, entrada: u16) -> Result<Lazo> {
    let orden = format!("echo \"{MARCA}$HOME\"; cat -- {}/token && echo && exec cat", pc.runtime);
    let mut ssh = ssh()
        .args(["-o", "ExitOnForwardFailure=yes"])
        .args(["-L", &format!("127.0.0.1:{entrada}:127.0.0.1:{}", pc.port), "--", &pc.ssh, &orden])
        .stderr(Stdio::piped())
        .spawn()
        .context(tr!("no pude usar ssh"))?;
    let (Some(vida), Some(sale), Some(mut queja)) = (ssh.stdin.take(), ssh.stdout.take(), ssh.stderr.take()) else {
        bail!(tr!("no pude hablar con ssh"));
    };
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for l in BufReader::new(sale).lines().map_while(Result::ok) {
            tx.send(l).ok();
        }
    });
    let motivo = std::thread::spawn(move || {
        let mut t = String::new();
        queja.read_to_string(&mut t).ok();
        t
    });
    let mut casa = None;
    let limite = Instant::now() + ESPERA;
    loop {
        match rx.recv_timeout(limite.saturating_duration_since(Instant::now())) {
            Ok(l) if casa.is_none() => casa = l.strip_prefix(MARCA).map(String::from),
            Ok(l) if l.trim().is_empty() => {}
            Ok(l) => {
                return Ok(Lazo {
                    ssh,
                    _vida: vida,
                    casa: casa.unwrap_or_default(),
                    clave: l.trim().into(),
                });
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                ssh.kill().ok();
                ssh.wait().ok();
                bail!(trf!("{} no contestó a tiempo", "{} didn't answer in time", pc.name));
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                ssh.wait().ok();
                let t = motivo.join().unwrap_or_default();
                let t = t
                    .lines()
                    .rfind(|l| !l.trim().is_empty())
                    .unwrap_or(tr!("ssh terminó sin decir por qué"))
                    .trim();
                match casa {
                    Some(_) => bail!(trf!(
                        "entré a {}, pero no pude leer la clave en {}: {t}",
                        "got into {}, but couldn't read the key in {}: {t}",
                        pc.name,
                        pc.runtime
                    )),
                    None => bail!(trf!(
                        "no pude entrar a {} por SSH: {t}",
                        "couldn't get into {} over SSH: {t}",
                        pc.name
                    )),
                }
            }
        }
    }
}

/// Lo que hay que tener mientras la ventana viva.
pub struct Conexion {
    pub serv: Servidor,
    /// false cuando se corta, true cuando vuelve.
    pub cambios: UnboundedReceiver<bool>,
    _turno: File,
}

/// Bloquea hasta quedar conectada. Una PC tiene una sola ventana, la haya abierto quien la haya abierto.
pub fn conectar(nombre: &str) -> Result<Conexion> {
    let mut pc = buscar(nombre)?;
    if pc.port == 0 {
        pc.port = 8790;
    }
    let dir = sistema::estado().context(tr!("no encuentro dónde guardar el estado"))?;
    std::fs::create_dir_all(&dir)?;
    let turno = File::create(dir.join(format!("remoto-{nombre}.lock")))?;
    if turno.try_lock().is_err() {
        bail!(trf!("{nombre} ya tiene una ventana abierta", "{nombre} already has an open window"));
    }
    let entrada = std::net::TcpListener::bind("127.0.0.1:0")?.local_addr()?.port();
    let mut lazo = tender(&pc, entrada)?;
    let serv = Servidor::con_clave(entrada, pc.port, &lazo.clave);
    if let Err(e) = serv.leer::<IgnoredAny>("/api/profiles") {
        lazo.ssh.kill().ok();
        lazo.ssh.wait().ok();
        bail!(trf!(
            "entré a {nombre}, pero ahí el Claude Manager no contesta en el puerto {}: {e:#}",
            "got into {nombre}, but its Claude Manager isn't answering on port {}: {e:#}",
            pc.port
        ));
    }
    let otra = Otra {
        nombre: pc.name.clone(),
        ssh: pc.ssh.clone(),
        casa: lazo.casa.clone(),
    };
    OTRA.set(otra).ok();
    let (tx, cambios) = unbounded();
    let (s, destino) = (serv.clone(), pc.ssh.clone());
    std::thread::spawn(move || compartir_portapapeles(destino));
    std::thread::spawn(move || sostener(pc, lazo, s, tx));
    Ok(Conexion {
        serv,
        cambios,
        _turno: turno,
    })
}

/// Si se corta (la otra PC se durmió, cambió la red) se vuelve a tender por la misma punta: la ventana se reconecta sola.
fn sostener(pc: Pc, mut lazo: Lazo, serv: Servidor, tx: UnboundedSender<bool>) {
    loop {
        lazo.ssh.wait().ok();
        if tx.unbounded_send(false).is_err() {
            return;
        }
        let mut pausa = 2;
        lazo = loop {
            std::thread::sleep(Duration::from_secs(pausa));
            match tender(&pc, serv.entrada) {
                Ok(l) => break l,
                Err(_) => pausa = (pausa * 2).min(30),
            }
        };
        serv.renovar(lazo.clave.clone());
        if tx.unbounded_send(true).is_err() {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_deja_pasar_nada_raro_al_shell_ni_a_ssh() {
        let pc = |ssh: &str, runtime: &str| Pc {
            name: "x".into(),
            ssh: ssh.into(),
            port: 8790,
            runtime: runtime.into(),
        };
        assert!(pc("yo@casa.local", "~/apps/cm/.runtime-8790").revisar().is_ok());
        let malos = [
            ("-oProxyCommand=x", "~/a"),
            ("a b", "~/a"),
            ("", "~/a"),
            ("yo@casa", "~/a; ls"),
            ("yo@casa", "$(x)"),
            ("yo@casa", ""),
        ];
        for (s, r) in malos {
            assert!(pc(s, r).revisar().is_err(), "{s} {r}");
        }
    }

    #[test]
    fn lo_copiado_llega_igual() {
        assert_eq!(de_hexa("c3b16f0a27"), Some("ño\n'".into()));
        assert_eq!(de_hexa(""), None);
        assert_eq!(de_hexa("zz"), None);
        assert_eq!(de_hexa("ññ"), None);
    }

    #[test]
    fn la_carpeta_de_la_terminal_va_como_un_solo_argumento() {
        let o = Otra {
            nombre: "x".into(),
            ssh: "yo@casa".into(),
            casa: "/home/yo".into(),
        };
        assert_eq!(o.terminal("/a b/d'e")[3], r#"cd -- '/a b/d'\''e' && exec "$SHELL" -l"#);
    }
}
