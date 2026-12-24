import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import 'package:flutter/foundation.dart';
import 'package:flutter_secure_storage/flutter_secure_storage.dart';
import 'package:shared_preferences/shared_preferences.dart';

import 'idioma.dart';
import 'registro.dart';

/// Dónde se guarda la clave de Groq. Se separa para poder probar sin el teléfono.
abstract class AlmacenClave {
  Future<String?> leer();
  Future<void> guardar(String clave);
  Future<void> borrar();
}

/// La clave vive en el almacenamiento seguro de Android (cifrado con el Keystore del teléfono), no en las preferencias
/// comunes: es la única clave de la persona que queda en el teléfono. Nunca se muestra ni se anota en el Registro.
class AlmacenClaveSegura implements AlmacenClave {
  static const _nombre = 'groq_api_key';
  final _s = const FlutterSecureStorage();

  @override
  Future<String?> leer() async {
    try {
      final k = await _s.read(key: _nombre);
      return (k == null || k.isEmpty) ? null : k;
    } catch (_) {
      return null; // sin almacenamiento seguro: es como no tener clave, y se dicta por la PC
    }
  }

  @override
  Future<void> guardar(String clave) => _s.write(key: _nombre, value: clave);

  @override
  Future<void> borrar() async {
    try {
      await _s.delete(key: _nombre);
    } catch (_) {
      // nada que borrar
    }
  }
}

/// Por qué Groq no pudo transcribir. Siempre se resuelve mandando el audio a la PC; esto es para el Registro y para
/// decirle a la persona qué pasó cuando importa (clave inválida).
class GroqFallo implements Exception {
  GroqFallo(this.motivo, {this.claveInvalida = false});

  final String motivo;
  final bool claveInvalida;

  @override
  String toString() => motivo;
}

/// Cuánto le queda a la cuenta de Groq. El plan gratuito no tiene saldo en dinero sino un cupo de 2000 pedidos por día que
/// Groq no reinicia a medianoche: lo repone de a uno (86 400 s / 2000 = 1 cada 43,2 s), por eso con un audio por minuto el
/// número casi no baja. Lo informa en cada respuesta (`x-ratelimit-limit-requests` / `x-ratelimit-remaining-requests`).
class CupoGroq {
  CupoGroq({
    required this.limite,
    required this.restantes,
    required this.cuando,
  });

  final int limite;
  final int restantes;
  final DateTime cuando;

  /// Lo que queda, de 0 a 1: alimenta la barra del panel.
  double get fraccion => limite <= 0 ? 0 : (restantes / limite).clamp(0.0, 1.0);
}

/// Dictado directo del teléfono a Groq (Whisper): el audio no pasa por la PC. Si no hay clave, no hay internet o Groq
/// responde con un error (límite del plan gratuito incluido), quien lo usa manda el audio a la PC como siempre.
class Groq extends ChangeNotifier {
  Groq({
    AlmacenClave? almacen,
    this.base = 'https://api.groq.com/openai/v1',
    this.modelo = 'whisper-large-v3-turbo',
    this.idioma = 'es',
    this.vocabulario = vocabularioPorDefecto,
    this.espera = const Duration(seconds: 12),
    HttpClient? http,
  }) : almacen = almacen ?? AlmacenClaveSegura(),
       _http = http ?? HttpClient();

  /// Nombres propios y términos técnicos que Whisper no conoce y escribe mal («Groq» salía «Grob»). Se mandan como
  /// pista (`prompt`): el modelo los toma como contexto y los escribe bien. Va corto a propósito, el tope es ~224 tokens.
  static const vocabularioPorDefecto =
      'Groq, Claude, Claude Code, Tailscale, Flutter, Whisper, APK, Gradle, Angular, PostgreSQL, Jira, Dart, Go.';

  /// La que usa la app. Las pruebas ponen otra.
  static Groq global = Groq();

  final AlmacenClave almacen;
  final String base;
  final String modelo;
  final String idioma;
  final String vocabulario;

  /// Cuánto se espera a Groq antes de rendirse y mandar a la PC. Corto a propósito: con mala señal es mejor el respaldo.
  final Duration espera;
  final HttpClient _http;

  Future<bool> get configurada async => (await almacen.leer()) != null;

  /// Interruptor de la persona: apagado, el dictado va siempre por la PC aunque haya clave. Se guarda en el teléfono.
  bool activa = true;

  /// Último dato del cupo que informó Groq (se actualiza con cada dictado). Null si todavía no hubo ninguno.
  CupoGroq? cupo;

  static const _kActiva = 'dictado_groq_activo';
  static const _kCupo = 'dictado_groq_cupo';

  /// Lee el interruptor y el último cupo guardados. Si no se puede, se queda con los valores por defecto.
  Future<void> cargar() async {
    try {
      final p = await SharedPreferences.getInstance();
      activa = p.getBool(_kActiva) ?? true;
      final c = p.getString(_kCupo);
      if (c != null) {
        final j = jsonDecode(c) as Map<String, dynamic>;
        cupo = CupoGroq(
          limite: j['l'] as int,
          restantes: j['r'] as int,
          cuando: DateTime.fromMillisecondsSinceEpoch(j['t'] as int),
        );
      }
      notifyListeners();
    } catch (_) {
      // sin preferencias: valores por defecto
    }
  }

  Future<void> cambiarActiva(bool v) async {
    activa = v;
    notifyListeners();
    try {
      final p = await SharedPreferences.getInstance();
      await p.setBool(_kActiva, v);
    } catch (_) {
      // se queda en memoria hasta cerrar la app
    }
  }

  /// Deja en el Registro las cabeceras de cupo tal como las manda Groq, con el código de respuesta. El medidor del cupo
  /// se alimenta de una sola de ellas; ver todas sirve para saber si de verdad bajan con cada audio.
  void _registrarCupo(HttpClientResponse res) {
    final partes = <String>[];
    res.headers.forEach((nombre, valores) {
      if (nombre.startsWith('x-ratelimit') || nombre == 'retry-after') {
        partes.add(
          '${nombre.replaceFirst('x-ratelimit-', '')}=${valores.join(',')}',
        );
      }
    });
    partes.sort();
    Registro.instancia.anotar(
      'Groq ${res.statusCode}: ${partes.isEmpty ? 'sin cabeceras de cupo' : partes.join(' · ')}',
    );
  }

  /// Anota el cupo que informan las cabeceras de una respuesta, si vienen.
  void _anotarCupo(HttpClientResponse res) {
    final l = int.tryParse(
      res.headers.value('x-ratelimit-limit-requests') ?? '',
    );
    final r = int.tryParse(
      res.headers.value('x-ratelimit-remaining-requests') ?? '',
    );
    if (l == null || r == null) return;
    cupo = CupoGroq(limite: l, restantes: r, cuando: DateTime.now());
    notifyListeners();
    SharedPreferences.getInstance()
        .then(
          (p) => p.setString(
            _kCupo,
            jsonEncode({
              'l': l,
              'r': r,
              't': cupo!.cuando.millisecondsSinceEpoch,
            }),
          ),
        )
        .catchError((_) => false);
  }

  Future<void> guardarClave(String clave) => almacen.guardar(clave.trim());

  Future<void> quitarClave() => almacen.borrar();

  /// El motivo cuando la clave no sirve. Tiene nombre porque los ajustes lo comparan para no guardarla.
  static String get claveRechazada =>
      tr('Groq rechazó la clave', 'Groq rejected the key');

  /// Pregunta a Groq si la clave sirve, sin mandar audio (lista los modelos). Devuelve null si anda, o el motivo.
  Future<String?> verificar() async {
    final k = await almacen.leer();
    if (k == null) return tr('No hay clave guardada', 'No key saved');
    try {
      final req = await _http.getUrl(Uri.parse('$base/models')).timeout(espera);
      req.headers.set(HttpHeaders.authorizationHeader, 'Bearer $k');
      final res = await req.close().timeout(espera);
      await res.drain<void>();
      if (res.statusCode == 200) return null;
      if (res.statusCode == 401) return claveRechazada;
      return tr(
        'Groq respondió ${res.statusCode}',
        'Groq answered ${res.statusCode}',
      );
    } on TimeoutException {
      return tr('Groq no contestó', 'Groq didn\'t answer');
    } catch (e) {
      return tr(
        'No se pudo llegar a Groq (${e.runtimeType})',
        'Couldn\'t reach Groq (${e.runtimeType})',
      );
    }
  }

  /// Transcribe un audio `.m4a` y devuelve el texto. Lanza [GroqFallo] si no puede.
  Future<String> transcribir(List<int> audio) async {
    final k = await almacen.leer();
    if (k == null) throw GroqFallo(tr('No hay clave de Groq', 'No Groq key'));
    final reloj = Stopwatch()..start();
    final limite = '----cmv3${DateTime.now().microsecondsSinceEpoch}';
    try {
      final req = await _http
          .postUrl(Uri.parse('$base/audio/transcriptions'))
          .timeout(espera);
      req.headers
        ..set(HttpHeaders.authorizationHeader, 'Bearer $k')
        ..set(
          HttpHeaders.contentTypeHeader,
          'multipart/form-data; boundary=$limite',
        );
      req.add(_cuerpo(limite, audio));
      final res = await req.close().timeout(espera);
      _anotarCupo(res);
      _registrarCupo(res);
      final texto = await res.transform(utf8.decoder).join().timeout(espera);
      if (res.statusCode == 401) {
        throw GroqFallo(claveRechazada, claveInvalida: true);
      }
      if (res.statusCode == 429) {
        throw GroqFallo(tr('Groq: se pasó del límite', 'Groq: over the limit'));
      }
      if (res.statusCode != 200) {
        throw GroqFallo(
          tr(
            'Groq respondió ${res.statusCode}',
            'Groq answered ${res.statusCode}',
          ),
        );
      }
      final j = jsonDecode(texto) as Map<String, dynamic>;
      Registro.instancia.anotar(
        tr(
          'Dictado por Groq en ${Registro.segundos(reloj.elapsed)} · ${(audio.length / 1024).round()} KB',
          'Dictation through Groq in ${Registro.segundos(reloj.elapsed)} · ${(audio.length / 1024).round()} KB',
        ),
      );
      final dictado = (j['text'] as String? ?? '').trim();
      // Con silencio o un audio casi vacío, Whisper a veces devuelve la pista tal cual: eso no es lo que se dijo.
      if (dictado.isNotEmpty && vocabulario.contains(dictado)) return '';
      return dictado;
    } on GroqFallo {
      rethrow;
    } on TimeoutException {
      throw GroqFallo(
        tr('Groq no contestó a tiempo', 'Groq didn\'t answer in time'),
      );
    } catch (e) {
      throw GroqFallo(
        tr(
          'No se pudo llegar a Groq (${e.runtimeType})',
          'Couldn\'t reach Groq (${e.runtimeType})',
        ),
      );
    }
  }

  /// Cuerpo `multipart/form-data` armado a mano: son cuatro campos y un archivo, no justifica otra dependencia.
  List<int> _cuerpo(String limite, List<int> audio) {
    final b = BytesBuilder();
    void campo(String nombre, String valor) => b.add(
      utf8.encode(
        '--$limite\r\nContent-Disposition: form-data; name="$nombre"\r\n\r\n$valor\r\n',
      ),
    );
    campo('model', modelo);
    campo('language', idioma);
    campo('response_format', 'json');
    campo('temperature', '0');
    if (vocabulario.isNotEmpty) campo('prompt', vocabulario);
    b
      ..add(
        utf8.encode(
          '--$limite\r\nContent-Disposition: form-data; name="file"; filename="dictado.m4a"\r\nContent-Type: audio/mp4\r\n\r\n',
        ),
      )
      ..add(audio)
      ..add(utf8.encode('\r\n--$limite--\r\n'));
    return b.takeBytes();
  }
}
