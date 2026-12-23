"""Worker de transcripcion: se corre con el python del venv de whisper-local (tiene faster-whisper).

Protocolo por stdin/stdout, una linea JSON por mensaje:
  <- {"id": 1, "path": "C:/.../audio.webm"}
  -> {"id": 1, "text": "..."}   o   {"id": 1, "error": "..."}
Avisa {"ready": true} cuando el modelo ya cargo. Todo el log va a stderr (stdout es solo protocolo).
El modelo queda cargado mientras el proceso viva: el manager lo mata por inactividad o al cambiar de modelo o idioma.
Modelo e idioma llegan por CPM_WHISPER_MODEL y CPM_WHISPER_LANG ("auto" = que Whisper detecte el idioma).
"""
import json
import os
import sys

from faster_whisper import WhisperModel

HERE = os.path.dirname(os.path.abspath(__file__))
MODELS_DIR = os.environ.get("CPM_WHISPER_MODELS", r"D:\PROYECTS\whisper-local\models")
MODEL = os.environ.get("CPM_WHISPER_MODEL", "large-v3")
LANG = os.environ.get("CPM_WHISPER_LANG", "es")


def emit(obj):
    sys.stdout.write(json.dumps(obj, ensure_ascii=True) + "\n")
    sys.stdout.flush()


def main():
    device, compute = "cpu", "int8"
    try:
        import ctranslate2
        if ctranslate2.get_cuda_device_count() > 0:
            device, compute = "cuda", "float16"
    except Exception:
        pass
    print(f"[whisper] {MODEL} {device}/{compute}", file=sys.stderr, flush=True)
    model = WhisperModel(MODEL, device=device, compute_type=compute, download_root=MODELS_DIR,
                         cpu_threads=os.cpu_count() or 4)
    emit({"ready": True})
    for line in sys.stdin:
        line = line.strip()
        if not line:
            continue
        req = json.loads(line)
        try:
            segs, _ = model.transcribe(req["path"], language=None if LANG == "auto" else LANG, vad_filter=True, beam_size=1,
                                       condition_on_previous_text=False)
            emit({"id": req["id"], "text": "".join(s.text for s in segs).strip()})
        except Exception as e:  # un audio roto no tiene que tirar abajo el worker
            emit({"id": req["id"], "error": f"{type(e).__name__}: {e}"})


if __name__ == "__main__":
    main()
