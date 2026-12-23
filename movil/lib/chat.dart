import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter/foundation.dart';

import 'api.dart';
import 'modelos.dart';
import 'registro.dart';
import 'textos.dart';

/// Un mensaje que ya salió hacia la PC y todavía no apareció en la conversación. Se muestra enseguida como «Enviando…»; pasa
/// a ser un mensaje normal cuando Claude lo registra, o queda marcado «sin confirmar» si no llega.
class Enviado {
  Enviado(this.texto);

  final String texto;
  bool sinConfirmar = false;

  /// Claude estaba trabajando cuando llegó: lo deja en su cola y lo registra al terminar el paso actual, así que que
  /// todavía no aparezca es lo esperado y no un fallo.
  bool enCola = false;

  /// Por qué no se confirmó, si el servidor lo dijo (diálogo abierto, Claude cerrado).
  String? motivo;
  Timer? _plazo;
}

/// Las últimas conversaciones vistas, en memoria. Volver a una sesión ya visitada la muestra al instante mientras el
/// servidor manda el historial de nuevo (que la reemplaza): con datos móviles esa espera era lo más notorio al ir y venir
/// entre sesiones. Guarda pocas a propósito (cada una son cientos de mensajes) y se vacía al desvincular.
class CacheDeChats {
  CacheDeChats({this.maximo = 3});

  static final CacheDeChats global = CacheDeChats();

  final int maximo;
  final _porSesion =
      <String, List<Mensaje>>{}; // un literal conserva el orden de inserción

  List<Mensaje>? de(String sesionId) => _porSesion[sesionId];

  void guardar(String sesionId, List<Mensaje> mensajes) {
    _porSesion
      ..remove(sesionId)
      ..[sesionId] = mensajes;
    while (_porSesion.length > maximo) {
      _porSesion.remove(_porSesion.keys.first);
    }
  }

  void olvidar() => _porSesion.clear();
}

/// La conversación de una sesión, en vivo. Mantiene abierto `/ws/chat/{id}`: el servidor manda el historial
/// (`reset`) y después cada mensaje nuevo (`add`); lo que se escribe viaja de vuelta como `send` y el servidor
/// lo tipea en la terminal de Claude. Quien escribe siempre es la sesión: acá no se edita nada.
class Chat extends ChangeNotifier {
  Chat(
    this.api,
    this.sesionId, {
    this.esperaBase = const Duration(seconds: 2),
    this.plazoConfirmacion = const Duration(seconds: 20),
    this.cache,
  }) {
    final previo = cache?.de(sesionId);
    if (previo != null) {
      mensajes.addAll(previo);
      cargado = true;
    }
  }

  /// Si hay caché, lo último visto de esta sesión se muestra de inmediato y al cerrar se guarda lo que había.
  final CacheDeChats? cache;

  final Api api;
  final String sesionId;
  final Duration esperaBase;

  /// Cuánto se espera a que un mensaje aparezca en la conversación antes de marcarlo «sin confirmar».
  final Duration plazoConfirmacion;

  /// Dice si la sesión está trabajando (lo conoce la pantalla, que ve el estado de la PC). Mientras trabaja, un mensaje
  /// sin confirmar está en la cola de Claude y se sigue esperando en vez de darlo por perdido.
  bool Function()? sesionOcupada;

  final List<Mensaje> mensajes = [];

  /// Claude todavía no arrancó la conversación (no hay historial): se muestra «esperando».
  bool esperando = false;

  /// Motivo por el que el servidor no dejó escribir (diálogo abierto, Claude cerrado). Se limpia al reintentar.
  String? bloqueo;
  bool conectado = false;
  bool cargado = false;

  /// Mensajes escritos sin conexión, a la espera de salir. Se mandan en orden apenas vuelve la conexión. Viven solo en
  /// memoria a propósito: un mensaje que se mandaría horas después, con otro contexto, es peor que perderlo; y cada uno se
  /// puede descartar antes de que salga.
  final List<String> pendientes = [];

  /// Mensajes ya mandados que esperan confirmación de la PC (se ven como «Enviando…»).
  final List<Enviado> enEnvio = [];

  WebSocket? _ws;

  /// Cuánto tarda en llegar el historial al abrir: si pasa de un segundo queda en el Registro.
  Stopwatch? _apertura;
  bool _activo = false;

  Future<void> iniciar() async {
    if (_activo) return;
    _activo = true;
    unawaited(_bucle());
  }

  @override
  void dispose() {
    for (final e in enEnvio) {
      e._plazo?.cancel();
    }
    if (mensajes.isNotEmpty) cache?.guardar(sesionId, List.of(mensajes));
    _activo = false;
    _ws?.close();
    super.dispose();
  }

  Future<void> _bucle() async {
    var intento = 0;
    while (_activo) {
      try {
        _apertura = Stopwatch()..start();
        final ws = await api.conectarWs('/ws/chat/$sesionId');
        _ws = ws;
        conectado = true;
        intento = 0;
        _vaciar(ws);
        notifyListeners();
        await for (final m in ws) {
          if (m is String) _recibir(m);
        }
      } catch (_) {
        // se reintenta abajo
      }
      _ws = null;
      if (!_activo) return;
      conectado = false;
      notifyListeners();
      intento = intento < 5 ? intento + 1 : 5;
      await Future<void>.delayed(esperaBase * intento);
    }
  }

  void _recibir(String texto) {
    final Map<String, dynamic> m;
    try {
      m = jsonDecode(texto) as Map<String, dynamic>;
    } catch (_) {
      return;
    }
    final ap = _apertura;
    if (ap != null && (m['t'] == 'wait' || m['t'] == 'reset')) {
      _apertura = null;
      Registro.instancia.anotarSiLento(
        'Chat: historial',
        ap.elapsed,
        texto.length,
      );
    }
    switch (m['t']) {
      case 'wait':
        mensajes.clear();
        esperando = true;
        cargado = true;
      case 'reset':
        mensajes
          ..clear()
          ..addAll(_items(m));
        _confirmar(_items(m));
        esperando = false;
        cargado = true;
      case 'add':
        // El servidor puede repetir un mensaje si reabre el archivo: el id lo deduplica.
        final conocidos = {for (final x in mensajes) x.id};
        final nuevos = _items(m)
            .where((x) => !conocidos.contains(x.id))
            .toList();
        mensajes.addAll(nuevos);
        _confirmar(nuevos);
        esperando = false;
      case 'blocked':
        bloqueo = T.motivoBloqueo(m['reason'] as String? ?? '');
        // Si la sesión no deja escribir, lo que se acaba de mandar no va a aparecer: se dice ahora, sin esperar el plazo.
        for (final e in enEnvio) {
          e.sinConfirmar = true;
          e.motivo = bloqueo;
          e._plazo?.cancel();
        }
      default:
        return;
    }
    notifyListeners();
  }

  List<Mensaje> _items(Map<String, dynamic> m) => [
    for (final x in (m['items'] as List? ?? const []))
      Mensaje.desde(x as Map<String, dynamic>),
  ];

  /// Un mensaje tuyo que apareció en la conversación ya está confirmado: deja de ser «Enviando…».
  void _confirmar(List<Mensaje> nuevos) {
    for (final m in nuevos) {
      if (m.rol != 'user') continue;
      final visto = _normalizar(m.texto);
      final i = enEnvio.indexWhere(
        (e) => _coincide(_normalizar(e.texto), visto),
      );
      if (i >= 0) {
        enEnvio[i]._plazo?.cancel();
        enEnvio.removeAt(i);
      }
    }
  }

  /// Claude Code guarda los textos largos (pegados o dictados) envueltos en `<pasted_content id="…">…</pasted_content>` y
  /// con saltos de más: comparar el texto crudo daba un «No se confirmó» falso aunque el mensaje hubiera llegado.
  static String _normalizar(String t) => t
      .replaceAll(RegExp(r'</?pasted_content[^>]*>'), ' ')
      .replaceAll(RegExp(r'\s+'), ' ')
      .trim();

  /// Igual, o el de la conversación contiene lo mandado (por si le agrega algo alrededor). Un texto vacío no confirma nada.
  static bool _coincide(String mandado, String visto) =>
      mandado.isNotEmpty && (mandado == visto || visto.contains(mandado));

  /// Anota un mensaje recién mandado y arranca el plazo para confirmarlo.
  @visibleForTesting
  void marcarEnviando(String texto) {
    final e = Enviado(texto);
    _armarPlazo(e);
    enEnvio.add(e);
    notifyListeners();
  }

  void _armarPlazo(Enviado e) {
    e._plazo = Timer(plazoConfirmacion, () {
      if (sesionOcupada?.call() == true) {
        e.enCola = true;
        _armarPlazo(e);
      } else {
        e.enCola = false;
        e.sinConfirmar = true;
      }
      notifyListeners();
    });
  }

  /// Vuelve a mandar tal cual un mensaje que no se confirmó. Primero lo saca de la lista, así no queda duplicado.
  bool reintentarEnviado(int i) {
    final texto = tomarEnviado(i);
    return texto != null && enviar(texto);
  }

  /// Saca de la lista un mensaje que no se confirmó y devuelve su texto, para ponerlo de nuevo en la caja y corregirlo.
  String? tomarEnviado(int i) {
    if (i < 0 || i >= enEnvio.length) return null;
    final texto = enEnvio[i].texto;
    descartarEnviado(i);
    return texto;
  }

  /// Quita de la lista un mensaje que no se confirmó (o que ya no interesa seguir).
  void descartarEnviado(int i) {
    if (i < 0 || i >= enEnvio.length) return;
    enEnvio[i]._plazo?.cancel();
    enEnvio.removeAt(i);
    notifyListeners();
  }

  void _vaciar(WebSocket ws) {
    if (pendientes.isEmpty) return;
    bloqueo = null;
    for (final t in pendientes) {
      ws.add(jsonEncode({'t': 'send', 'text': t}));
      marcarEnviando(t);
    }
    pendientes.clear();
  }

  /// Quita un mensaje de la cola antes de que salga.
  void descartar(int i) {
    if (i < 0 || i >= pendientes.length) return;
    pendientes.removeAt(i);
    notifyListeners();
  }

  /// Manda un mensaje a la sesión. Sin conexión lo deja en la cola (y devuelve true: ya no hay que conservar el texto en
  /// la caja). Devuelve false solo si el mensaje está vacío.
  ///
  /// Con [ya] el servidor lo manda con Ctrl+X Ctrl+S (enviar ya) en vez de dejarlo en la cola de Claude. Sin conexión
  /// [ya] no aplica: lo que queda en la cola local sale como un mensaje común.
  bool enviar(String texto, {bool ya = false}) {
    final t = texto.trim();
    if (t.isEmpty) return false;
    final ws = _ws;
    if (ws == null) {
      pendientes.add(t);
      notifyListeners();
      return true;
    }
    bloqueo = null;
    ws.add(jsonEncode({'t': 'send', 'text': t, if (ya) 'now': true}));
    marcarEnviando(t);
    notifyListeners();
    return true;
  }

  /// Una tecla de control para la terminal de Claude: `esc` interrumpe el trabajo, `ctrlc` lo cancela.
  bool tecla(String k) {
    final ws = _ws;
    if (ws == null) return false;
    ws.add(jsonEncode({'t': 'key', 'k': k}));
    return true;
  }
}
