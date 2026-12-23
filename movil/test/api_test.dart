import 'dart:convert';
import 'dart:io';

import 'package:claude_manager_v3/api.dart';
import 'package:claude_manager_v3/modelos.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:shared_preferences/shared_preferences.dart';

/// Servidor falso que imita lo que el servidor hace con la vinculación y con `/api/state`:
/// `POST /login` con el campo `k` devuelve la cookie `cpm_s`; lo demás exige esa cookie.
class _Falso {
  late HttpServer srv;
  final List<String> pedidos = [];
  String? ultimaCookie;
  String? ultimoOrigin;

  Future<String> iniciar() async {
    srv = await HttpServer.bind('127.0.0.1', 0);
    srv.listen((req) async {
      pedidos.add('${req.method} ${req.uri.path}');
      ultimaCookie = req.headers.value(HttpHeaders.cookieHeader);
      ultimoOrigin = req.headers.value('Origin');
      if (req.uri.path == '/login' && req.method == 'POST') {
        final cuerpo = await utf8.decoder.bind(req).join();
        if (cuerpo == 'k=buena') {
          req.response.headers.add(
            HttpHeaders.setCookieHeader,
            'cpm_s=SESION123; Path=/; HttpOnly; Secure',
          );
          req.response.statusCode = 303;
        } else if (cuerpo == 'k=otra') {
          req.response.statusCode = 303; // sin cookie: respuesta inesperada
        } else {
          req.response.statusCode = 401;
        }
      } else if (ultimaCookie != 'cpm_s=SESION123' &&
          ultimaCookie != 'cpm3=TOKEN') {
        req.response.statusCode = 401;
      } else if (req.uri.path == '/api/state') {
        req.response.headers.contentType = ContentType.json;
        req.response.write(
          jsonEncode({
            'boot': 'abc',
            'workspaces': [
              {
                'id': 'w1',
                'name': 'Acme',
                'color': 'blue',
                'collapsed': false,
                'notes': '',
                'order': 0,
              },
            ],
            'sessions': [
              {
                'id': 's1',
                'workspace': 'w1',
                'name': 'app-demo',
                'profile': 'personal',
                'cwd': '/x',
                'kind': 'claude',
                'order': 0,
                'alive': true,
                'state': 'working',
                'detail': 'trabajando…',
                'campoNuevoQueLaAppNoConoce': 1,
              },
              {
                'id': 's2',
                'workspace': 'w1',
                'name': 'orq',
                'profile': 'personal',
                'cwd': '/y',
                'kind': 'claude',
                'order': 1,
                'alive': false,
                'state': 'idle',
                'detail': '',
                'orchestrator': {'maxRounds': 3},
              },
            ],
            'tasks': [],
            'jobs': [],
            'runs': [],
          }),
        );
      } else if (req.uri.path == '/api/eco') {
        req.response.write(
          jsonEncode({'recibido': await utf8.decoder.bind(req).join()}),
        );
      } else {
        req.response.statusCode = 404;
        req.response.write('no existe');
      }
      await req.response.close();
    });
    return 'http://127.0.0.1:${srv.port}';
  }

  Future<void> cerrar() => srv.close(force: true);
}

void main() {
  late _Falso falso;
  late String base;

  setUp(() async {
    SharedPreferences.setMockInitialValues({});
    falso = _Falso();
    base = await falso.iniciar();
  });
  tearDown(() => falso.cerrar());

  group('leerDireccion', () {
    test('dirección sola: se le pone https', () {
      final r = Api.leerDireccion('pc.tail1234.ts.net');
      expect(r.base, 'https://pc.tail1234.ts.net');
      expect(r.clave, isNull);
    });

    test('enlace completo: saca la clave y conserva el puerto', () {
      final r = Api.leerDireccion('https://pc.ts.net:8443/login?k=ABC-123');
      expect(r.base, 'https://pc.ts.net:8443');
      expect(r.clave, 'ABC-123');
    });
  });

  group('vincular', () {
    test(
      'clave buena: guarda base y cookie, y quedan en el teléfono',
      () async {
        final api = Api();
        await api.vincular(base, 'buena');
        expect(api.vinculada, isTrue);
        expect(api.cookie, 'cpm_s=SESION123');

        final otra = Api();
        await otra.cargar();
        expect(otra.base, base);
        expect(otra.cookie, 'cpm_s=SESION123');
      },
    );

    test('clave mala: 401 con mensaje claro y no queda vinculada', () async {
      final api = Api();
      await expectLater(
        api.vincular(base, 'mala'),
        throwsA(isA<ApiError>().having((e) => e.status, 'status', 401)),
      );
      expect(api.vinculada, isFalse);
    });

    test(
      'sin clave en ningún lado: falla antes de llamar al servidor',
      () async {
        final api = Api();
        await expectLater(api.vincular(base, ''), throwsA(isA<ApiError>()));
        expect(falso.pedidos, isEmpty);
      },
    );

    test(
      'el servidor responde sin cookie: error, no queda vinculada',
      () async {
        final api = Api();
        await expectLater(api.vincular(base, 'otra'), throwsA(isA<ApiError>()));
        expect(api.vinculada, isFalse);
      },
    );

    test(
      'la clave viaja en el cuerpo del pedido y no en la dirección',
      () async {
        await Api().vincular('$base/login?k=buena', '');
        expect(falso.pedidos.single, 'POST /login');
      },
    );
  });

  group('pedidos', () {
    test('sin vincular no sale ningún pedido', () async {
      final api = Api();
      await expectLater(
        api.obtener('/api/state'),
        throwsA(isA<ApiError>().having((e) => e.status, 'status', 401)),
      );
      expect(falso.pedidos, isEmpty);
    });

    test(
      'con la sesión vinculada manda la cookie y entiende el estado',
      () async {
        final api = Api();
        await api.vincular(base, 'buena');
        final e = Estado.desde(
          await api.obtener('/api/state') as Map<String, dynamic>,
        );
        expect(falso.ultimaCookie, 'cpm_s=SESION123');
        expect(e.boot, 'abc');
        expect(e.workspaces.single.nombre, 'Acme');
        expect(e.sesiones.map((s) => s.nombre), ['app-demo', 'orq']);
        expect(e.sesiones[0].estado, 'working');
        expect(e.sesiones[0].esOrquestador, isFalse);
        expect(e.sesiones[1].esOrquestador, isTrue);
      },
    );

    test('cookie vencida: 401 con el aviso de volver a vincular', () async {
      final api = Api()
        ..base = base
        ..cookie = 'cpm_s=VIEJA';
      await expectLater(
        api.obtener('/api/state'),
        throwsA(
          isA<ApiError>().having(
            (e) => e.message,
            'message',
            contains('vincular'),
          ),
        ),
      );
    });

    test('un error del servidor llega con su texto', () async {
      final api = Api();
      await api.vincular(base, 'buena');
      await expectLater(
        api.obtener('/api/nada'),
        throwsA(isA<ApiError>().having((e) => e.status, 'status', 404)),
      );
    });

    test(
      'en modo local, lo que modifica algo lleva el Origin del servidor',
      () async {
        final api = Api()..usarLocal(base, 'TOKEN');
        await api.enviar('POST', '/api/eco', {'a': 1});
        expect(falso.ultimoOrigin, base);
        expect(falso.ultimaCookie, 'cpm3=TOKEN');
      },
    );

    test('desvincular borra la cookie y la deja borrada al reabrir', () async {
      final api = Api();
      await api.vincular(base, 'buena');
      await api.desvincular();
      expect(api.vinculada, isFalse);
      final otra = Api();
      await otra.cargar();
      expect(otra.vinculada, isFalse);
    });
  });

  test('Estado tolera campos nuevos y faltantes', () {
    final e = Estado.desde({
      'sessions': [
        {'id': 'x'},
      ],
    });
    expect(e.sesiones.single.nombre, '');
    expect(e.sesiones.single.estado, 'idle');
    expect(e.workspaces, isEmpty);
  });
}
