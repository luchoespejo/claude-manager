//! Graba el micrófono con el programa de audio del sistema: el audio queda en memoria y no toca el disco.
//! Linux: parecord (PipeWire o PulseAudio) y, si no está, arecord (ALSA). En otros sistemas `abrir` dice que no se puede.
use std::{
    io::Read,
    process::{Child, Command, Stdio},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use anyhow::{Result, bail};

const HZ: u32 = 16_000; // con lo que trabaja Whisper: grabar a más sería mandar de más
const TRAMO: usize = HZ as usize / 10 * 2; // una décima de segundo
const TOPE: usize = HZ as usize * 2 * 600; // diez minutos
const SILENCIO: f32 = 0.004;
const PAUSA: usize = 15; // décimas sin voz que cierran una frase
const ESPERA: usize = 30; // décimas que se guardan mientras nadie habla: el comienzo de la primera palabra no se pierde

const GRABADORES: [(&str, &[&str]); 2] = [
    (
        "parecord",
        &[
            "--raw",
            "--format=s16le",
            "--rate=16000",
            "--channels=1",
            "--latency-msec=50",
            "--client-name=Claude Manager",
        ],
    ),
    ("arecord", &["-q", "-t", "raw", "-f", "S16_LE", "-r", "16000", "-c", "1"]),
];

#[derive(Default)]
struct Grabado {
    audio: Vec<u8>,
    niveles: Vec<f32>, // uno por décima
    fin: bool,
    motivo: String, // lo que dijo el grabador al cortarse
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Oido {
    Nada,
    Hablando,
    Pausa, // se habló y se dejó de hablar
}

/// Se compara con el ruido de fondo de esa misma grabación: un ventilador no es alguien hablando. El tope es para cuando se habla
/// sin parar: ahí hasta lo más bajo es voz.
fn oir(niveles: &[f32]) -> Oido {
    let mut v = niveles.to_vec();
    v.sort_by(f32::total_cmp);
    let fondo = v.get(v.len() / 10).copied().unwrap_or(0.);
    let voz = (fondo * 2.5).clamp(0.01, 0.04);
    let con_voz = |n: &&f32| **n > voz;
    // Un golpe en la mesa dura menos que una palabra.
    if niveles.iter().filter(con_voz).count() < 3 {
        return Oido::Nada;
    }
    match niveles.iter().rev().take(PAUSA).any(|n| con_voz(&n)) {
        true => Oido::Hablando,
        false => Oido::Pausa,
    }
}

/// Al soltarlo deja de grabar.
pub struct Microfono {
    proceso: Child,
    datos: Arc<Mutex<Grabado>>,
}

/// Si el hilo que graba se cayó con el candado tomado, lo grabado hasta ahí sigue sirviendo: mejor eso que cerrar la ventana.
fn tomar(datos: &Mutex<Grabado>) -> MutexGuard<'_, Grabado> {
    datos.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Microfono {
    pub fn abrir() -> Result<Self> {
        for (programa, args) in GRABADORES {
            let r = Command::new(programa)
                .args(args)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn();
            match r {
                Ok(p) => return Ok(Self::escuchar(p)),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => bail!(trf!("No se pudo usar el micrófono: {e}", "Couldn't use the microphone: {e}")),
            }
        }
        if !cfg!(target_os = "linux") {
            bail!(tr!("Esta ventana todavía no graba el micrófono en este sistema"));
        }
        bail!(tr!("Para dictar hace falta parecord (PipeWire o PulseAudio) o arecord (ALSA)"))
    }

    fn escuchar(mut proceso: Child) -> Self {
        let datos = Arc::new(Mutex::new(Grabado::default()));
        let (d, salida, errores) = (datos.clone(), proceso.stdout.take(), proceso.stderr.take());
        std::thread::spawn(move || {
            let mut tramo = vec![0; TRAMO];
            if let Some(mut s) = salida {
                while s.read_exact(&mut tramo).is_ok() {
                    let mut g = tomar(&d);
                    g.audio.extend_from_slice(&tramo);
                    g.niveles.push(nivel(&tramo));
                    if g.audio.len() >= TOPE {
                        g.fin = true; // el grabador sigue vivo hasta que lo suelten: no se puede esperar a que cierre
                        break;
                    }
                }
            }
            // Cerrada su salida, el grabador termina y con él sus errores.
            let mut motivo = String::new();
            errores.map(|mut e| e.read_to_string(&mut motivo));
            let mut g = tomar(&d);
            (g.fin, g.motivo) = (true, motivo.trim().into());
        });
        Self { proceso, datos }
    }

    /// Los últimos `n` niveles, del más viejo al más nuevo.
    pub fn niveles(&self, n: usize) -> Vec<f32> {
        let g = tomar(&self.datos);
        g.niveles[g.niveles.len().saturating_sub(n)..].to_vec()
    }

    /// Si se está hablando. Mientras no, tira lo viejo: dejarlo escuchando no junta audio que nadie va a transcribir.
    pub fn oido(&self) -> Oido {
        let mut g = tomar(&self.datos);
        let o = oir(&g.niveles);
        let sobran = g.niveles.len().saturating_sub(ESPERA);
        if o == Oido::Nada && sobran > 0 {
            g.niveles.drain(..sobran);
            g.audio.drain(..sobran * TRAMO);
        }
        o
    }

    pub fn segundos(&self) -> usize {
        tomar(&self.datos).niveles.len() / 10
    }

    /// Se cortó solo: llegó al tope o el grabador falló.
    pub fn terminado(&self) -> bool {
        tomar(&self.datos).fin
    }

    pub fn mudo(&self) -> bool {
        tomar(&self.datos).niveles.iter().all(|n| *n < SILENCIO)
    }

    /// Deja de grabar y devuelve el audio como WAV. Con silencio no hay nada que transcribir: Whisper inventaría una frase.
    pub fn cerrar(self) -> Result<Vec<u8>> {
        let g = tomar(&self.datos);
        if g.audio.is_empty() && !g.motivo.is_empty() {
            bail!(trf!(
                "No se pudo usar el micrófono: {}",
                "Couldn't use the microphone: {}",
                g.motivo
            ));
        }
        if g.niveles.iter().all(|n| *n < SILENCIO) {
            bail!(tr!(
                "No llegó sonido del micrófono. Fijate que no esté silenciado y que sea el elegido en el sistema"
            ));
        }
        Ok(wav(&g.audio))
    }
}

impl Drop for Microfono {
    fn drop(&mut self) {
        self.proceso.kill().ok();
        self.proceso.wait().ok();
    }
}

/// Cuánto se oye en un tramo, de 0 a 1.
fn nivel(b: &[u8]) -> f32 {
    let suma: f32 = b
        .as_chunks::<2>()
        .0
        .iter()
        .map(|m| (i16::from_le_bytes(*m) as f32 / 32768.).powi(2))
        .sum();
    (suma / (b.len() / 2).max(1) as f32).sqrt()
}

fn wav(audio: &[u8]) -> Vec<u8> {
    let n = audio.len() as u32;
    let mut v = Vec::with_capacity(audio.len() + 44);
    v.extend(b"RIFF");
    v.extend((n + 36).to_le_bytes());
    v.extend(b"WAVEfmt ");
    v.extend(16u32.to_le_bytes());
    v.extend(1u16.to_le_bytes()); // sin comprimir
    v.extend(1u16.to_le_bytes()); // un canal
    v.extend(HZ.to_le_bytes());
    v.extend((HZ * 2).to_le_bytes());
    v.extend(2u16.to_le_bytes());
    v.extend(16u16.to_le_bytes());
    v.extend(b"data");
    v.extend(n.to_le_bytes());
    v.extend(audio);
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn una_pausa_cierra_la_frase_y_el_ruido_no_la_abre() {
        let tramo = |n: f32, veces: usize| vec![n; veces];
        let ventilador = tramo(0.008, 30);
        assert_eq!(oir(&[]), Oido::Nada);
        assert_eq!(oir(&ventilador), Oido::Nada);
        assert_eq!(
            oir(&[ventilador.clone(), tramo(0.3, 1), tramo(0.008, 15)].concat()),
            Oido::Nada,
            "un golpe"
        );
        let frase = [ventilador, tramo(0.08, 12), tramo(0.008, 8), tramo(0.06, 6)].concat();
        assert_eq!(oir(&frase), Oido::Hablando, "una pausa corta no la cierra");
        assert_eq!(oir(&[frase, tramo(0.008, 15)].concat()), Oido::Pausa);
        assert_eq!(oir(&tramo(0.07, 40)), Oido::Hablando, "hablar sin parar no es ruido de fondo");
    }

    #[test]
    fn el_nivel_va_de_cero_a_uno() {
        assert_eq!(nivel(&[0; 200]), 0.);
        let fuerte: Vec<u8> = [i16::MIN; 100].iter().flat_map(|m| m.to_le_bytes()).collect();
        assert_eq!(nivel(&fuerte), 1.);
        assert_eq!(nivel(&[]), 0.);
    }

    #[test]
    fn el_wav_dice_cuanto_mide() {
        let w = wav(&[1, 2, 3, 4]);
        assert_eq!(w.len(), 48);
        assert_eq!((&w[..4], &w[8..12], &w[36..40]), (&b"RIFF"[..], &b"WAVE"[..], &b"data"[..]));
        assert_eq!(
            (w[4..8].to_vec(), w[40..44].to_vec()),
            (40u32.to_le_bytes().to_vec(), 4u32.to_le_bytes().to_vec())
        );
        assert_eq!(w[24..28], 16_000u32.to_le_bytes());
    }
}
