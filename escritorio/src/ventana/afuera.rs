//! Lo que se abre fuera de la ventana: el navegador, VS Code o el programa de carpetas.
//! Con otra PC, `/api/open` abriría las cosas en la pantalla de allá: se usan los programas de acá sobre los archivos de allá.
use std::{path::Path, rc::Rc};

use super::*;
use crate::{
    api::{Resuelta, codificar},
    menu::Accion,
    portapapeles,
    remoto::{self, Otra},
};

/// La de Microsoft solo anda en su VS Code. La otra es para los libres, como el paquete `code` de Arch.
const SSH_DE_MICROSOFT: &str = "ms-vscode-remote.remote-ssh";
const SSH_LIBRE: &str = "jeanp413.open-remote-ssh";

/// Por qué no se abrió y qué se puede copiar para seguir a mano.
struct Falla {
    motivo: String,
    boton: &'static str,
    copia: String,
}

impl Ventana {
    pub fn abrir_en(&mut self, como: &'static str, que: &str, cx: &mut Context<Self>) {
        self.abrir_linea(como, que, 0, cx);
    }

    pub(super) fn abrir_linea(&mut self, como: &'static str, que: &str, linea: u32, cx: &mut Context<Self>) {
        let Some(o) = remoto::otra() else {
            return self.pedir("POST", "/api/open".into(), json!({"how": como, "target": que, "line": linea}), cx);
        };
        match como {
            "browser" if que.starts_with("https://") || que.starts_with("http://") => {
                if !cfg!(target_os = "linux") {
                    return cx.open_url(que);
                }
                if let Err(e) = remotas::correr_aca("xdg-open", &[que.into()], None) {
                    self.avisar(trf!("No se pudo abrir: {e}", "Couldn't open it: {e}"), cx);
                }
            }
            "vscode" | "folder" => self.abrir_lo_de_alla(o, como == "vscode", que, linea, cx),
            _ => self.avisar(
                trf!(
                    "No se pudo abrir: eso está en {}, solo se puede abrir allá",
                    "Couldn't open it: that is on {}, it can only be opened there",
                    o.nombre
                ),
                cx,
            ),
        }
    }

    /// Desde acá no se sabe si una ruta de allá es carpeta o archivo, y las dos cosas se abren distinto: se le pregunta al servidor.
    fn abrir_lo_de_alla(&self, o: &'static Otra, codigo: bool, que: &str, linea: u32, cx: &Context<Self>) {
        let (serv, que) = (self.serv.clone(), que.to_string());
        let t = cx.background_executor().spawn(async move {
            let r: Resuelta = serv.leer_con("/api/resolve", &[("path", &que)]).map_err(|e| Falla {
                motivo: format!("{e:#}"),
                boton: tr!("Copiar la ruta"),
                copia: que.clone(),
            })?;
            match codigo {
                _ if !r.exists => Err(Falla {
                    motivo: trf!("no existe en {}", "it doesn't exist on {}", o.nombre),
                    boton: tr!("Copiar la ruta"),
                    copia: r.path,
                }),
                true => en_codigo(o, &r, linea),
                false => en_carpetas(o, &r),
            }
        });
        cx.spawn(async move |this, cx| {
            let Err(f) = t.await else { return };
            this.update(cx, |v, cx| {
                let copiar: Accion = Rc::new(move |v, _, cx| {
                    portapapeles::copiar(f.copia.clone(), cx);
                    v.contar(tr!("Copiado"), cx);
                });
                v.mostrar_aviso(
                    trf!("No se pudo abrir: {}", "Couldn't open it: {}", f.motivo).into(),
                    true,
                    Some((f.boton, copiar)),
                    cx,
                );
            })
            .ok();
        })
        .detach();
    }
}

fn en_codigo(o: &Otra, r: &Resuelta, linea: u32) -> Result<(), Falla> {
    let casa = crate::sistema::casa().unwrap_or_default();
    // Sin la extensión, VS Code abre igual una ventana que no conecta y no dice por qué.
    if !sabe_ssh(&casa) {
        let cual = if casa.join(".vscode-oss").is_dir() {
            SSH_LIBRE
        } else {
            SSH_DE_MICROSOFT
        };
        return Err(Falla {
            motivo: tr!("a VS Code le falta la extensión para trabajar por SSH. Los pasos están en docs/INSTALACION.md").into(),
            boton: tr!("Copiar el comando"),
            copia: format!("code --install-extension {cual}"),
        });
    }
    // En Windows `code` es un .cmd, y sin la extensión no se lo encuentra.
    let code = if cfg!(windows) { "code.cmd" } else { "code" };
    remotas::correr_aca(code, &para_codigo(&o.ssh, r, linea), None).map_err(|e| Falla {
        motivo: trf!("VS Code no arrancó ({e})", "VS Code didn't start ({e})"),
        boton: tr!("Copiar la ruta"),
        copia: r.path.clone(),
    })
}

/// VS Code adivina por el nombre si lo de allá es carpeta o archivo: la barra final y el renglón se lo dicen.
fn para_codigo(ssh: &str, r: &Resuelta, linea: u32) -> Vec<String> {
    let mut args = vec!["--remote".into(), format!("ssh-remote+{ssh}")];
    if r.dir {
        args.push(format!("{}/", r.path.trim_end_matches('/')));
    } else {
        args.extend(["--goto".into(), format!("{}:{}", r.path, linea.max(1))]);
    }
    args
}

fn sabe_ssh(casa: &Path) -> bool {
    [".vscode-oss", ".vscode"].iter().any(|d| {
        std::fs::read_to_string(casa.join(d).join("extensions/extensions.json"))
            .is_ok_and(|t| t.contains(SSH_LIBRE) || t.contains(SSH_DE_MICROSOFT))
    })
}

/// Se llama al programa de carpetas por su nombre: `xdg-open` mandaría una dirección `sftp://` al navegador.
fn en_carpetas(o: &Otra, r: &Resuelta) -> Result<(), Falla> {
    let falla = |motivo: &str| Falla {
        motivo: motivo.into(),
        boton: tr!("Copiar la ruta"),
        copia: r.path.clone(),
    };
    if !cfg!(target_os = "linux") {
        return Err(falla(tr!("en este sistema el programa de carpetas no abre las de otra PC")));
    }
    let cual = Command::new("xdg-mime").args(["query", "default", "inode/directory"]).output();
    let cual = cual
        .map(|s| String::from_utf8_lossy(&s.stdout).trim().to_string())
        .unwrap_or_default();
    if cual.is_empty() {
        return Err(falla(tr!("no hay un programa de carpetas elegido")));
    }
    let abrio = Command::new("gtk-launch")
        .args([&cual, &direccion(&o.ssh, r)])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    match abrio {
        Ok(s) if s.success() => Ok(()),
        _ => Err(falla(tr!("el programa de carpetas no arrancó"))),
    }
}

/// La carpeta, o la que contiene al archivo.
fn direccion(ssh: &str, r: &Resuelta) -> String {
    let carpeta = match r.path.rsplit_once('/') {
        Some((madre, _)) if !r.dir => madre,
        _ => r.path.trim_end_matches('/'),
    };
    let partes: Vec<_> = carpeta.split('/').map(codificar).collect();
    format!("sftp://{ssh}{}/", partes.join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hay(path: &str, dir: bool) -> Resuelta {
        Resuelta {
            path: path.into(),
            dir,
            exists: true,
            ..Default::default()
        }
    }

    #[test]
    fn la_direccion_lleva_a_la_carpeta() {
        assert_eq!(direccion("pc", &hay("/home/x/mi repo", true)), "sftp://pc/home/x/mi%20repo/");
        assert_eq!(direccion("yo@pc", &hay("/home/x/a#b/c.rs", false)), "sftp://yo@pc/home/x/a%23b/");
        assert_eq!(direccion("pc", &hay("/", true)), "sftp://pc/");
        assert_eq!(direccion("pc", &hay("/hosts", false)), "sftp://pc/");
    }

    #[test]
    fn a_codigo_se_le_dice_si_es_carpeta_o_archivo() {
        let pide = |r, l| para_codigo("pc", &r, l)[2..].join(" ");
        assert_eq!(pide(hay("/x/app.v2", true), 0), "/x/app.v2/");
        assert_eq!(pide(hay("/x/Makefile", false), 0), "--goto /x/Makefile:1");
        assert_eq!(pide(hay("/x/a.rs", false), 7), "--goto /x/a.rs:7");
    }
}
