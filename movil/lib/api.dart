import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import 'package:shared_preferences/shared_preferences.dart';

import 'idioma.dart';
import 'registro.dart';

class ApiError implements Exception {
  ApiError(this.status, this.message);
  final int status;
  final String message;
  @override
  String toString() => message;
}

/// Una PC con la que este teléfono quedó vinculado: su dirección y la cookie que devolvió al vincular.
class Host {
  const Host(this.base, this.cookie);

  final String base;
  final String cookie;

  /// El nombre corto que se muestra: la primera parte de la dirección de Tailscale («notebook» en
  /// «notebook.tail1234.ts.net»). Dos PC de la misma tailnet no pueden tener el mismo nombre de máquina.
  String get nombre {
    final h = Uri.tryParse(base)?.host ?? base;
    return h.split('.').first;
  }

  Map<String, String> toJson() => {'base': base, 'cookie': cookie};

  static Host? desde(Object? j) {
    if (j is! Map) return null;
    final b = j['base'], c = j['cookie'];
    return b is String && c is String && b.isNotEmpty && c.isNotEmpty
        ? Host(b, c)
        : null;
  }
}

/// Habla con el servidor de Claude Manager en la PC. Hay dos formas de identificarse, las mismas que acepta el servidor:
/// por Tailscale, con la cookie `cpm_s` que se obtiene una sola vez con la clave remota y se guarda en el teléfono;
/// o en la misma máquina (pruebas y escritorio), con el token local como cookie `cpm3`.
class Api {
  Api({HttpClient? http})
    : _http =
          http ??
          (HttpClient()..connectionTimeout = const Duration(seconds: 10));

  static const cookieRemota = 'cpm_s';
  static const cookieLocal = 'cpm3';

  String base = '';

  /// Valor completo del encabezado Cookie ("cpm_s=abc"). Vacío si todavía no se vinculó.
  String cookie = '';

  /// Solo en pruebas locales: el origen que el servidor exige a los pedidos que modifican algo.
  bool local = false;

  final HttpClient _http;

  /// Las PC vinculadas. `base` y `cookie` son siempre las de la activa, así que el resto de la app no sabe que hay varias.
  List<Host> hosts = const [];

  /// Las vinculadas, y la activa aunque no esté en la lista (modo local de pruebas, que no se guarda).
  List<Host> get conActiva => hosts.any((h) => h.base == base)
      ? hosts
      : [if (vinculada) Host(base, cookie), ...hosts];

  bool get vinculada => base.isNotEmpty && cookie.isNotEmpty;

  /// Entra con el token de la misma máquina, sin vincular. No se guarda: vale mientras dure el proceso.
  void usarLocal(String base, String token) {
    this.base = base;
    cookie = '$cookieLocal=$token';
    local = true;
  }

  Future<void> cargar() async {
    try {
      final p = await SharedPreferences.getInstance();
      final guardados = <Host>[];
      try {
        final t = p.getString('hosts');
        if (t != null) {
          for (final j in jsonDecode(t) as List) {
            final h = Host.desde(j);
            if (h != null) guardados.add(h);
          }
        }
      } catch (_) {
        // un JSON roto no debe dejar la app sin conexión: se cae al vínculo único de antes
      }
      final base0 = p.getString('base') ?? '';
      final cookie0 = p.getString('cookie') ?? '';
      // Versiones anteriores guardaban una sola PC en `base` y `cookie`: pasa a ser la primera de la lista.
      if (guardados.isEmpty && base0.isNotEmpty && cookie0.isNotEmpty) {
        guardados.add(Host(base0, cookie0));
      }
      hosts = guardados;
      final activa = p.getString('host_activo');
      final h =
          guardados.where((x) => x.base == activa).firstOrNull ??
          guardados.firstOrNull;
      base = h?.base ?? base0;
      cookie = h?.cookie ?? '';
    } on Exception catch (e) {
      // Sin poder leer lo guardado se abre como «sin vincular» y se muestra la conexión, en vez de dejar la app en blanco.
      errorAlGuardar = '${e.runtimeType}: $e';
      Registro.instancia.anotar(
        tr(
          'No se pudo leer lo guardado: $errorAlGuardar',
          'Couldn\'t read the saved data: $errorAlGuardar',
        ),
      );
    }
  }

  /// Guarda el vínculo en el teléfono. Si el guardado falla, la vinculación de esta sesión sigue valiendo (ya está en
  /// memoria); lo único que se pierde es que haya que volver a vincular al reabrir la app. Se anota para poder mostrarlo.
  String? errorAlGuardar;

  Future<void> _guardar() async {
    try {
      final p = await SharedPreferences.getInstance();
      await p.setString('hosts', jsonEncode([for (final h in hosts) h]));
      await p.setString('host_activo', base);
      // También el formato de antes: si se vuelve a una versión vieja, sigue encontrando la PC activa.
      await p.setString('base', base);
      await p.setString('cookie', cookie);
      errorAlGuardar = null;
    } on Exception catch (e) {
      errorAlGuardar = '${e.runtimeType}: $e';
      Registro.instancia.anotar(
        tr(
          'No se pudo guardar el vínculo: $errorAlGuardar',
          'Couldn\'t save the link: $errorAlGuardar',
        ),
      );
    }
  }

  /// Quita la PC activa. Si quedan otras, pasa a la primera; si no, el teléfono queda sin vincular.
  Future<void> desvincular() async {
    Registro.instancia.anotar(tr('Desvinculado', 'Unlinked'));
    hosts = [
      for (final h in hosts)
        if (h.base != base) h,
    ];
    final h = hosts.firstOrNull;
    if (h == null) {
      cookie = '';
    } else {
      base = h.base;
      cookie = h.cookie;
    }
    await _guardar();
  }

  /// Pasa a hablar con otra de las PC vinculadas. Quien llama tiene que rehacer el controlador: el estado que tiene
  /// es el de la anterior.
  Future<void> cambiarA(Host h) async {
    if (!hosts.any((x) => x.base == h.base)) return;
    base = h.base;
    cookie = h.cookie;
    local = false;
    Registro.instancia.anotar('Cambio a ${h.nombre}');
    await _guardar();
  }

  /// Acepta la dirección sola ("pc.tail1234.ts.net") o el enlace completo que muestra la PC
  /// ("https://…/login?k=CLAVE"); en ese caso la clave sale del enlace.
  static ({String base, String? clave}) leerDireccion(String texto) {
    var s = texto.trim();
    if (!s.contains('://')) s = 'https://$s';
    final u = Uri.parse(s);
    final origen = '${u.scheme}://${u.host}${u.hasPort ? ':${u.port}' : ''}';
    return (base: origen, clave: u.queryParameters['k']);
  }

  /// Vincula este teléfono con la PC: manda la clave remota y guarda la cookie que devuelve el servidor.
  Future<void> vincular(String direccion, String clave) async {
    final d = leerDireccion(direccion);
    final k = clave.trim().isNotEmpty ? clave.trim() : (d.clave ?? '');
    if (k.isEmpty) {
      throw ApiError(
        400,
        tr('Falta la clave remota', 'The remote key is missing'),
      );
    }
    final req = await _http.postUrl(Uri.parse('${d.base}/login'));
    req.followRedirects = false;
    req.headers.contentType = ContentType(
      'application',
      'x-www-form-urlencoded',
      charset: 'utf-8',
    );
    req.write('k=${Uri.encodeQueryComponent(k)}');
    // Sin tope, una PC que no contesta deja la pantalla «Conectando…» para siempre.
    final res = await req.close().timeout(const Duration(seconds: 20));
    final cuerpo = await res
        .transform(utf8.decoder)
        .join()
        .timeout(const Duration(seconds: 20));
    if (res.statusCode == 429) {
      throw ApiError(
        429,
        tr(
          'Demasiados intentos. Probá en unos minutos.',
          'Too many attempts. Try again in a few minutes.',
        ),
      );
    }
    if (res.statusCode == 401) {
      throw ApiError(401, tr('Clave incorrecta', 'Wrong key'));
    }
    String? valor;
    for (final c
        in res.headers[HttpHeaders.setCookieHeader] ?? const <String>[]) {
      final par = c.split(';').first;
      if (par.startsWith('$cookieRemota=')) valor = par;
    }
    if (valor == null) {
      throw ApiError(
        res.statusCode,
        cuerpo.isEmpty
            ? tr(
                'El servidor no devolvió la sesión',
                'The server didn\'t return the session',
              )
            : tr(
                'Respuesta inesperada de la PC',
                'Unexpected answer from the PC',
              ),
      );
    }
    base = d.base;
    cookie = valor;
    local = false;
    // Vincular otra vez la misma PC (clave nueva) reemplaza su entrada en vez de duplicarla.
    hosts = [
      for (final h in hosts)
        if (h.base != base) h,
      Host(base, cookie),
    ];
    Registro.instancia.anotar(
      tr('Vinculado con ${d.base}', 'Linked with ${d.base}'),
    );
    await _guardar();
  }

  /// El estado que muestra la app. `lite=1` deja afuera los workers de orquestadores (cientos de KB que la app no usa); un
  /// servidor que todavía no lo entiende manda el estado completo y funciona igual.
  static const rutaEstado = '/api/state?lite=1';

  Future<dynamic> obtener(String ruta) => _pedir('GET', ruta);

  /// Para las rutas que devuelven texto plano (un archivo, un diff) y no JSON.
  Future<String> obtenerTexto(String ruta) async =>
      (await _pedir('GET', ruta, null, true)) as String;

  /// Para las rutas que devuelven un binario (una imagen). Mismo vínculo y mismos errores que el resto.
  Future<Uint8List> obtenerBytes(String ruta) async {
    if (!vinculada) {
      throw ApiError(
        401,
        tr('Todavía no está vinculada con la PC', 'Not linked with the PC yet'),
      );
    }
    final reloj = Stopwatch()..start();
    final req = await _http.openUrl('GET', Uri.parse('$base$ruta'));
    req.headers.set(HttpHeaders.cookieHeader, cookie);
    req.headers.set(cabeceraIdioma, Idioma.codigo);
    final res = await req.close();
    final b = BytesBuilder(copy: false);
    await for (final parte in res) {
      b.add(parte);
    }
    final bytes = b.takeBytes();
    Registro.instancia.anotarSiLento(
      'GET ${ruta.split('?').first}',
      reloj.elapsed,
      bytes.length,
    );
    if (res.statusCode == 401) {
      throw ApiError(
        401,
        tr(
          'La sesión con la PC venció. Hay que vincular de nuevo.',
          'The session with the PC expired. You have to link it again.',
        ),
      );
    }
    if (res.statusCode >= 400) {
      final texto = utf8.decode(bytes, allowMalformed: true).trim();
      throw ApiError(
        res.statusCode,
        texto.isEmpty ? 'Error ${res.statusCode}' : texto,
      );
    }
    return bytes;
  }

  /// Manda bytes crudos (un audio, una imagen) y devuelve la respuesta JSON. El servidor decide el tipo por el contenido
  /// o por `tipo`; no se confía en el nombre.
  Future<dynamic> enviarBytes(String ruta, List<int> bytes, String tipo) async {
    if (!vinculada) {
      throw ApiError(
        401,
        tr('Todavía no está vinculada con la PC', 'Not linked with the PC yet'),
      );
    }
    final reloj = Stopwatch()..start();
    final req = await _http.postUrl(Uri.parse('$base$ruta'));
    req.headers.set(HttpHeaders.cookieHeader, cookie);
    req.headers.set(cabeceraIdioma, Idioma.codigo);
    if (local) req.headers.set('Origin', base);
    req.headers.set(HttpHeaders.contentTypeHeader, tipo);
    req.add(bytes);
    final res = await req.close();
    final texto = await res.transform(utf8.decoder).join();
    // Subir un audio o una imagen es lo que más tarda con mala señal: queda anotado cuánto pesó y cuánto demoró.
    Registro.instancia.anotarSiLento('POST $ruta', reloj.elapsed, bytes.length);
    if (res.statusCode == 401) {
      throw ApiError(
        401,
        tr(
          'La sesión con la PC venció. Hay que vincular de nuevo.',
          'The session with the PC expired. You have to link it again.',
        ),
      );
    }
    if (res.statusCode >= 400) {
      throw ApiError(
        res.statusCode,
        texto.isEmpty ? 'Error ${res.statusCode}' : texto.trim(),
      );
    }
    return texto.isEmpty ? null : jsonDecode(texto);
  }

  Future<dynamic> enviar(String metodo, String ruta, [Object? cuerpo]) =>
      _pedir(metodo, ruta, cuerpo);

  Future<dynamic> _pedir(
    String metodo,
    String ruta, [
    Object? cuerpo,
    bool crudo = false,
  ]) async {
    if (!vinculada) {
      throw ApiError(
        401,
        tr('Todavía no está vinculada con la PC', 'Not linked with the PC yet'),
      );
    }
    final reloj = Stopwatch()..start();
    final req = await _http.openUrl(metodo, Uri.parse('$base$ruta'));
    req.headers.set(HttpHeaders.cookieHeader, cookie);
    req.headers.set(cabeceraIdioma, Idioma.codigo);
    // El servidor local exige que lo que modifica algo venga de su propio origen.
    if (local && metodo != 'GET') req.headers.set('Origin', base);
    if (cuerpo != null) {
      req.headers.contentType = ContentType.json;
      req.write(jsonEncode(cuerpo));
    }
    final res = await req.close();
    final texto = await res.transform(utf8.decoder).join();
    Registro.instancia.anotarSiLento(
      '$metodo ${ruta.split('?').first}',
      reloj.elapsed,
      texto.length,
    );
    if (res.statusCode == 401) {
      throw ApiError(
        401,
        tr(
          'La sesión con la PC venció. Hay que vincular de nuevo.',
          'The session with the PC expired. You have to link it again.',
        ),
      );
    }
    if (res.statusCode >= 400) {
      throw ApiError(
        res.statusCode,
        texto.isEmpty ? 'Error ${res.statusCode}' : texto.trim(),
      );
    }
    if (crudo) return texto;
    if (texto.isEmpty) return null;
    return jsonDecode(texto);
  }

  /// Abre un WebSocket del servidor con la misma identidad que los pedidos normales. El servidor exige que el
  /// `Origin` sea el de la propia PC, igual que a la página web.
  Future<WebSocket> conectarWs(String ruta) {
    if (!vinculada) {
      throw ApiError(
        401,
        tr('Todavía no está vinculada con la PC', 'Not linked with the PC yet'),
      );
    }
    final u = Uri.parse(base);
    return WebSocket.connect(
      '${u.scheme == 'https' ? 'wss' : 'ws'}://${u.authority}$ruta',
      headers: {HttpHeaders.cookieHeader: cookie, 'Origin': base},
    ).timeout(const Duration(seconds: 10));
  }

  /// Avisos del servidor (`/ws/events`): cada vez que algo cambia manda `{"t":"changed"}`. La app no interpreta el
  /// contenido, solo vuelve a pedir lo que muestra. El flujo termina cuando se corta la conexión; quien lo escucha
  /// decide cuándo reconectar.
  Stream<void> eventos() async* {
    final ws = await conectarWs('/ws/events');
    try {
      await for (final m in ws) {
        if (m is String && m.contains('"changed"')) yield null;
      }
    } finally {
      await ws.close();
    }
  }
}
