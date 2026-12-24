import 'dart:async';
import 'dart:io';

import 'package:flutter/foundation.dart';
import 'package:path_provider/path_provider.dart';
import 'package:record/record.dart';

import 'api.dart';
import 'groq.dart';
import 'idioma.dart';
import 'registro.dart';

/// Lo mínimo que la app necesita de un micrófono. Se separa del paquete `record` para poder probar el dictado entero
/// sin hardware: las pruebas ponen una grabadora falsa.
abstract class Grabadora {
  /// Pide (o confirma) el permiso de micrófono. false si la persona lo negó.
  Future<bool> permiso();

  Future<void> iniciar();

  /// Corta la grabación y devuelve el audio, o null si no se grabó nada.
  Future<List<int>?> detener();

  Future<void> cancelar();

  Future<void> liberar();
}

/// Grabadora real: AAC en un `.m4a` temporal. El servidor reconoce el tipo `audio/mp4` y Whisper lo lee; el archivo se
/// borra apenas se leyó, el audio no queda guardado en el teléfono.
class GrabadoraReal implements Grabadora {
  final _r = AudioRecorder();
  String? _ruta;

  @override
  Future<bool> permiso() => _r.hasPermission();

  @override
  Future<void> iniciar() async {
    final dir = await getTemporaryDirectory();
    _ruta = '${dir.path}/dictado-${DateTime.now().millisecondsSinceEpoch}.m4a';
    await _r.start(
      const RecordConfig(
        encoder: AudioEncoder.aacLc,
        sampleRate: 16000,
        numChannels: 1,
        // Para voz alcanza y sobra: sube 4 veces menos que con la calidad por defecto, que importa con datos móviles.
        bitRate: 32000,
      ),
      path: _ruta!,
    );
  }

  @override
  Future<List<int>?> detener() async {
    final ruta = await _r.stop() ?? _ruta;
    _ruta = null;
    if (ruta == null) return null;
    final f = File(ruta);
    try {
      return await f.readAsBytes();
    } finally {
      if (f.existsSync()) f.deleteSync();
    }
  }

  @override
  Future<void> cancelar() async {
    await _r.cancel();
    final r = _ruta;
    _ruta = null;
    if (r != null && File(r).existsSync()) {
      File(r).deleteSync();
    }
  }

  @override
  Future<void> liberar() => _r.dispose();
}

enum EtapaDictado { listo, grabando, transcribiendo, revisando, error }

/// El dictado: grabar, mandar el audio a la PC (Whisper local) y devolver el texto para corregirlo antes de enviarlo.
/// Nada llega a la sesión hasta que la persona toca «Enviar».
class Dictado extends ChangeNotifier {
  Dictado(this.api, this.grabadora, {this.groq});

  final Api api;
  final Grabadora grabadora;

  /// Si hay clave de Groq se prueba primero (directo del teléfono, sin pasar por la PC); si no sirve, va a la PC.
  final Groq? groq;

  /// Quién transcribió lo que se ve para revisar: `Groq` o `PC`.
  String motor = '';

  /// Audios más cortos que esto se descartan: casi seguro fue un toque sin querer.
  static const minimo = Duration(milliseconds: 600);

  EtapaDictado etapa = EtapaDictado.listo;
  int segundos = 0;
  String texto = '';
  String? error;

  Timer? _tic;
  final _reloj = Stopwatch();
  bool _cerrado = false;

  Future<void> iniciar() async {
    if (etapa == EtapaDictado.grabando ||
        etapa == EtapaDictado.transcribiendo) {
      return;
    }
    error = null;
    if (!await grabadora.permiso()) {
      _fallar(
        tr(
          'El permiso del micrófono está denegado',
          'Microphone permission is denied',
        ),
      );
      return;
    }
    try {
      await grabadora.iniciar();
    } catch (_) {
      _fallar(tr('No se pudo empezar a grabar', 'Couldn\'t start recording'));
      return;
    }
    unawaited(_precalentarPc());
    segundos = 0;
    _reloj
      ..reset()
      ..start();
    etapa = EtapaDictado.grabando;
    _tic = Timer.periodic(const Duration(seconds: 1), (_) {
      segundos = _reloj.elapsed.inSeconds;
      notifyListeners();
    });
    notifyListeners();
  }

  Future<void> detener() async {
    if (etapa != EtapaDictado.grabando) return;
    _tic?.cancel();
    _reloj.stop();
    final corto = _reloj.elapsed < minimo;
    List<int>? audio;
    try {
      audio = await grabadora.detener();
    } catch (_) {
      _fallar(
        tr('No se pudo cerrar la grabación', 'Couldn\'t finish the recording'),
      );
      return;
    }
    if (corto || audio == null || audio.isEmpty) {
      etapa = EtapaDictado.listo;
      notifyListeners();
      return;
    }
    etapa = EtapaDictado.transcribiendo;
    notifyListeners();
    final directo = await _porGroq(audio);
    if (_cerrado) return;
    if (directo != null) {
      texto = directo.trim();
      motor = 'Groq';
      etapa = EtapaDictado.revisando;
      notifyListeners();
      return;
    }
    try {
      final reloj = Stopwatch()..start();
      final j = await api.enviarBytes(
        '/api/transcribe',
        audio,
        'audio/mp4',
      ) as Map<String, dynamic>;
      if (_cerrado) return;
      Registro.instancia.anotar(
        tr(
          'Dictado por la PC en ${Registro.segundos(reloj.elapsed)} · ${(audio.length / 1024).round()} KB',
          'Dictation through the PC in ${Registro.segundos(reloj.elapsed)} · ${(audio.length / 1024).round()} KB',
        ),
      );
      texto = (j['text'] as String? ?? '').trim();
      motor = 'PC';
      etapa = EtapaDictado.revisando;
      notifyListeners();
    } on ApiError catch (e) {
      _fallar(
        e.status == 501
            ? tr(
                'La PC no tiene Whisper instalado',
                'The PC doesn\'t have Whisper installed',
              )
            : e.message,
      );
    } catch (_) {
      _fallar(tr('No se pudo llegar a la PC', 'Couldn\'t reach the PC'));
    }
  }

  /// Prueba Groq. Devuelve el texto, o null si no hay clave o falló (y entonces se usa la PC). Que falle no es un error
  /// para la persona: queda anotado en el Registro y el dictado sigue por el otro camino.
  /// Carga el modelo en la PC mientras se habla: así la transcripción no espera el arranque. Solo si el dictado va a ir
  /// por la PC: con Groq activo y con clave no se usa, y cargarlo igual gasta ~2 GB de RAM y CPU sin necesidad.
  Future<void> _precalentarPc() async {
    if (await _usaGroq()) return;
    try {
      await api.enviar('POST', '/api/transcribe/warm');
    } catch (_) {
      // el precalentamiento es solo una ayuda: si falla, la transcripción arranca el modelo cuando haga falta
    }
  }

  Future<bool> _usaGroq() async {
    final g = groq;
    return g != null && g.activa && await g.configurada;
  }

  Future<String?> _porGroq(List<int> audio) async {
    final g = groq;
    if (g == null || !await _usaGroq()) return null;
    try {
      return await g.transcribir(audio);
    } on GroqFallo catch (e) {
      Registro.instancia.anotar(
        tr(
          'Dictado: ${e.motivo}; se usa la PC',
          'Dictation: ${e.motivo}; using the PC',
        ),
      );
      return null;
    }
  }

  /// Descarta lo que haya y vuelve a empezar a grabar.
  Future<void> repetir() async {
    texto = '';
    etapa = EtapaDictado.listo;
    await iniciar();
  }

  void _fallar(String mensaje) {
    error = mensaje;
    etapa = EtapaDictado.error;
    if (!_cerrado) notifyListeners();
  }

  @override
  void dispose() {
    _cerrado = true;
    _tic?.cancel();
    if (etapa == EtapaDictado.grabando) {
      grabadora.cancelar();
    }
    grabadora.liberar();
    super.dispose();
  }
}
