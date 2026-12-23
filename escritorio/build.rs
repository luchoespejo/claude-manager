//! Le pone a la ventana su versión y, en Windows, su ícono.
use std::process::Command;

fn git(args: &[&str]) -> Option<String> {
    let s = Command::new("git").args(args).output().ok().filter(|s| s.status.success())?;
    Some(String::from_utf8(s.stdout).ok()?.trim().to_string()).filter(|t| !t.is_empty())
}

fn main() {
    // Sin esto, después de un commit se seguiría mostrando el anterior. `--git-path` sirve también dentro de un worktree.
    for que in ["HEAD", "logs/HEAD"] {
        if let Some(p) = git(&["rev-parse", "--git-path", que]) {
            println!("cargo:rerun-if-changed={p}");
        }
    }
    for que in ["build.rs", "recursos/app.ico"] {
        println!("cargo:rerun-if-changed={que}");
    }
    // Solo el commit etiquetado es una versión publicada.
    let version = git(&["describe", "--tags", "--exact-match", "--match", "v[0-9]*"]).unwrap_or_default();
    let commit = git(&["rev-parse", "--short=7", "HEAD"]).unwrap_or_default();
    println!("cargo:rustc-env=CM_VERSION={version}");
    println!("cargo:rustc-env=CM_COMMIT={commit}");
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|s| s == "windows") {
        icono(&version);
    }
}

/// Desde Linux lo compila `llvm-rc`, que está en el contenedor de `scripts/empaquetar.sh`. Sin él se puede chequear igual.
fn icono(version: &str) {
    let mut r = winresource::WindowsResource::new();
    r.set_icon("recursos/app.ico")
        .set("ProductName", "Claude Manager")
        .set("FileDescription", "Claude Manager")
        .set("ProductVersion", version);
    if let Err(e) = r.compile() {
        println!("cargo:warning=el .exe queda sin ícono: {e}");
    }
}
