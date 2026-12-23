import 'dart:convert';
import 'dart:io';

import 'package:claude_manager_v3/api.dart';
import 'package:claude_manager_v3/controlador.dart';
import 'package:flutter_test/flutter_test.dart';

/// Servidor falso con lo que usa el controlador: estado, permisos, decisión y el WebSocket de avisos.
class _Falso {
  late HttpServer srv;
  final permisos = <Map<String, dynamic>>[];
  final sockets = <WebSocket>[];
  final decisiones = <String>[];
  int estadoPedidos = 0;
  int statusDecision = 204;
  String? cookieWs;
  String? originWs;

  Future<String> iniciar() async {
    srv = await HttpServer.bind('127.0.0.1', 0);
    srv.listen((req) async {
      final r = req.response;
      if (req.uri.path == '/ws/events') {
        cookieWs = req.headers.value(HttpHeaders.cookieHeader);
        originWs = req.headers.value('Origin');
        final ws = await WebSocketTransformer.upgrade(req);
        sockets.add(ws);
        return;
      }
      if (req.headers.value(HttpHeaders.cookieHeader) != 'cpm3=T') {
        r.statusCode = 401;
      } else if (req.uri.path == '/api/state') {
        estadoPedidos++;
        r.write(
          jsonEncode({
            'boot': 'b',
            'workspaces': [
              {'id': 'w', 'name': 'Acme'},
            ],
            'sessions': [
              {
                'id': 's1',
                'workspace': 'w',
                'name': 'app-demo',
                'kind': 'claude',
                'state': 'attention',
              },
            ],
          }),
        );
      } else if (req.uri.path == '/api/permissions') {
        r.write(jsonEncode(permisos));
      } else if (req.uri.path.startsWith('/api/permissions/') &&
          req.method == 'POST') {
        decisiones.add(
          '${req.uri.pathSegments.last} ${await utf8.decoder.bind(req).join()}',
        );
        r.statusCode = statusDecision;
      } else {
        r.statusCode = 404;
      }
      await r.close();
    });
    return 'http://127.0.0.1:${srv.port}';
  }

  Future<void> cerrar() async {
    for (final s in sockets) {
      await s.close();
    }
    await srv.close(force: true);
  }
}

Map<String, dynamic> _perm(String id, double t) => {
  'id': id,
  'sid': 's1',
  'tool': 'Bash',
  'input': {'command': 'ls'},
  'created': t,
};

void main() {
  late _Falso falso;
  late Api api;
  late Controlador c;

  setUp(() async {
    falso = _Falso();
    final base = await falso.iniciar();
    api = Api()..usarLocal(base, 'T');
    c = Controlador(api, esperaBase: const Duration(milliseconds: 50));
  });
  tearDown(() async {
    c.dispose();
    await falso.cerrar();
  });

  test('refrescar trae estado y permisos, ordenados por antigüedad', () async {
    falso.permisos.addAll([_perm('b', 2), _perm('a', 1)]);
    await c.refrescar();
    expect(c.conectada, isTrue);
    expect(c.estado!.sesiones.single.nombre, 'app-demo');
    expect(c.permisos.map((p) => p.id), ['a', 'b']);
    expect(c.nombreDeSesion('s1'), 'app-demo');
    expect(c.nombreDeWorkspace('w'), 'Acme');
  });

  test('sin la cookie correcta queda con error y sin conexión', () async {
    final mala = Controlador(Api()..usarLocal(api.base, 'MALA'));
    await mala.refrescar();
    expect(mala.conectada, isFalse);
    expect(mala.error, isNotNull);
    mala.dispose();
  });

  test(
    'decidir manda la decisión, saca la fila al instante y vuelve a pedir',
    () async {
      falso.permisos.add(_perm('a', 1));
      await c.refrescar();
      final antes = falso.estadoPedidos;
      falso.permisos.clear();
      await c.decidir(c.permisos.single, true);
      expect(falso.decisiones.single, 'a {"decision":"allow"}');
      expect(c.permisos, isEmpty);
      expect(falso.estadoPedidos, greaterThan(antes));
    },
  );

  test('rechazar manda deny', () async {
    falso.permisos.add(_perm('a', 1));
    await c.refrescar();
    await c.decidir(c.permisos.single, false);
    expect(falso.decisiones.single, 'a {"decision":"deny"}');
  });

  test('si el pedido ya no estaba pendiente (404) no es error', () async {
    falso.permisos.add(_perm('a', 1));
    await c.refrescar();
    falso.statusDecision = 404;
    falso.permisos.clear();
    await c.decidir(c.permisos.single, true);
    expect(c.permisos, isEmpty);
  });

  test('si falla de verdad (500) la fila vuelve y el error sube', () async {
    falso.permisos.add(_perm('a', 1));
    await c.refrescar();
    falso.statusDecision = 500;
    await expectLater(
      c.decidir(c.permisos.single, true),
      throwsA(isA<ApiError>()),
    );
    expect(c.permisos.map((p) => p.id), ['a']);
  });

  test(
    'un aviso del servidor hace que se vuelva a pedir, con cookie y Origin',
    () async {
      await c.iniciar();
      await _esperar(() => falso.sockets.isNotEmpty);
      expect(falso.cookieWs, 'cpm3=T');
      expect(falso.originWs, api.base);
      falso.permisos.add(_perm('nuevo', 5));
      falso.sockets.first.add('{"t":"changed"}');
      await _esperar(() => c.permisos.isNotEmpty);
      expect(c.permisos.single.id, 'nuevo');
    },
  );

  test('si se corta la conexión, reconecta sola', () async {
    await c.iniciar();
    await _esperar(() => falso.sockets.length == 1);
    await falso.sockets.first.close();
    await _esperar(() => falso.sockets.length == 2);
    expect(c.conectada, isTrue);
  });
}

Future<void> _esperar(bool Function() cond) async {
  for (var i = 0; i < 100; i++) {
    if (cond()) return;
    await Future<void>.delayed(const Duration(milliseconds: 50));
  }
  fail('no pasó lo esperado a tiempo');
}
