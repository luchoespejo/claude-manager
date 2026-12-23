import 'dart:async';
import 'dart:io';

import 'package:claude_manager_v3/api.dart';
import 'package:claude_manager_v3/chat.dart';
import 'package:claude_manager_v3/controlador.dart';
import 'package:claude_manager_v3/guardado.dart';
import 'package:claude_manager_v3/modelos.dart';
import 'package:claude_manager_v3/registro.dart';
import 'package:flutter_test/flutter_test.dart';

/// Guardado en memoria que anota lo que se le pide.
class _Mem implements Guardado {
  _Mem([this.guardado]);

  Map<String, dynamic>? guardado;
  int escrituras = 0;
  bool borrado = false;

  @override
  Future<Map<String, dynamic>?> leer() async => guardado;

  @override
  Future<void> escribir(Map<String, dynamic> estado) async {
    escrituras++;
    guardado = estado;
  }

  @override
  Future<void> borrar() async {
    borrado = true;
    guardado = null;
  }
}

/// Api que no contesta sola: cada pedido queda esperando hasta que la prueba lo libere, para ver cuáles salieron a la vez.
class _Api extends Api {
  _Api() {
    base = 'https://pc.ts.net';
    cookie = 'cpm_s=x';
  }

  final pedidos = <String>[];
  final _esperando = <String, Completer<dynamic>>{};
  Map<String, dynamic> estado = {
    'boot': 'b',
    'workspaces': [
      {'id': 'w', 'name': 'W'},
    ],
    'sessions': [
      {'id': 's1', 'workspace': 'w', 'name': 'trabaja', 'kind': 'claude'},
    ],
    'jobs': [
      {'id': 'enorme', 'log': 'x' * 1000},
    ],
  };

  @override
  Future<dynamic> obtener(String ruta) {
    pedidos.add(ruta);
    final c = Completer<dynamic>();
    _esperando[ruta] = c;
    return c.future;
  }

  @override
  Stream<void> eventos() => StreamController<void>().stream; // abierto y callado

  void liberarTodo() {
    for (final e in _esperando.entries) {
      e.value.complete(switch (e.key) {
        Api.rutaEstado => estado,
        '/api/permissions' => [],
        '/api/usage' => <String, dynamic>{},
        _ => [],
      });
    }
    _esperando.clear();
  }
}

void main() {
  setUp(Registro.instancia.borrar);

  group('Controlador: pedidos', () {
    test('estado, permisos, consumo y cuentas salen a la vez, no uno detrás del otro', () async {
      final api = _Api();
      final c = Controlador(api, guardado: _Mem());
      final f = c.refrescar();
      await Future<void>.delayed(Duration.zero);
      // Ninguno contestó todavía y los siete ya están pedidos (los dos de Jira leen el caché de la PC).
      expect(
        api.pedidos,
        unorderedEquals([
          Api.rutaEstado,
          '/api/permissions',
          '/api/usage',
          '/api/profiles',
          '/api/m/jira/cards',
          '/api/m/jira/events',
          '/api/m/orch',
        ]),
      );
      api.liberarTodo();
      await f;
      expect(c.estado!.sesiones.single.nombre, 'trabaja');
    });

    test('las cuentas y el consumo no se piden en cada refresco, solo una vez por minuto', () async {
      final api = _Api();
      final c = Controlador(api, guardado: _Mem());
      for (var i = 0; i < 3; i++) {
        final f = c.refrescar();
        await Future<void>.delayed(Duration.zero);
        api.liberarTodo();
        await f;
      }
      expect(api.pedidos.where((r) => r == Api.rutaEstado), hasLength(3));
      expect(api.pedidos.where((r) => r == '/api/usage'), hasLength(1));
      expect(api.pedidos.where((r) => r == '/api/profiles'), hasLength(1));
    });

    test('pasado el minuto vuelven a pedirse', () async {
      final api = _Api();
      final c = Controlador(api, guardado: _Mem(), cuentasCada: Duration.zero);
      for (var i = 0; i < 2; i++) {
        final f = c.refrescar();
        await Future<void>.delayed(Duration.zero);
        api.liberarTodo();
        await f;
      }
      expect(api.pedidos.where((r) => r == '/api/usage'), hasLength(2));
    });
  });

  group('Controlador: último estado guardado', () {
    test(
      'al abrir muestra lo guardado mientras llega lo nuevo, y lo dice',
      () async {
        final mem = _Mem({
          'boot': 'b',
          'workspaces': [
            {'id': 'w', 'name': 'W'},
          ],
          'sessions': [
            {'id': 's9', 'workspace': 'w', 'name': 'de ayer', 'kind': 'claude'},
          ],
        });
        final api = _Api(); // no contesta: es la señal mala
        final c = Controlador(api, guardado: mem);
        await c.iniciar();
        await Future<void>.delayed(Duration.zero);
        await Future<void>.delayed(Duration.zero);
        expect(c.estado!.sesiones.single.nombre, 'de ayer');
        expect(c.conectada, isFalse);
        expect(c.actualizando, isTrue);
        // Llega lo nuevo: reemplaza a lo guardado.
        api.liberarTodo();
        await Future<void>.delayed(Duration.zero);
        await Future<void>.delayed(Duration.zero);
        expect(c.estado!.sesiones.single.nombre, 'trabaja');
        expect(c.actualizando, isFalse);
        c.dispose();
      },
    );

    test(
      'guarda solo lo que se muestra (sin jobs) y no repite si no cambió nada',
      () async {
        final api = _Api();
        final mem = _Mem();
        final c = Controlador(api, guardado: mem, cuentasCada: Duration.zero);
        for (var i = 0; i < 2; i++) {
          final f = c.refrescar();
          await Future<void>.delayed(Duration.zero);
          api.liberarTodo();
          await f;
        }
        await Future<void>.delayed(Duration.zero);
        expect(
          mem.guardado!.keys,
          unorderedEquals(['boot', 'workspaces', 'sessions']),
        );
        expect(mem.escrituras, 1);
      },
    );

    test('olvidar borra lo guardado', () async {
      final mem = _Mem({'boot': 'b'});
      await Controlador(_Api(), guardado: mem).olvidar();
      expect(mem.borrado, isTrue);
    });

    test('un guardado dañado se ignora', () async {
      final api = _Api();
      final c = Controlador(
        api,
        guardado: _Mem({'sessions': 'no es una lista'}),
      );
      await c.iniciar();
      await Future<void>.delayed(Duration.zero);
      await Future<void>.delayed(Duration.zero);
      expect(c.estado, isNull);
      c.dispose();
    });
  });

  group('Caché de conversaciones', () {
    Mensaje m(String id) => Mensaje(id: id, rol: 'user', texto: 'hola $id');

    test('una conversación vista se muestra al volver, antes de que llegue el historial', () {
      final cache = CacheDeChats();
      final a = Chat(_Api(), 's1', cache: cache);
      a.mensajes.addAll([m('1'), m('2')]);
      a.dispose();
      final b = Chat(_Api(), 's1', cache: cache);
      expect(b.mensajes.map((x) => x.id), ['1', '2']);
      expect(b.cargado, isTrue);
      b.dispose();
    });

    test('sin caché el chat arranca vacío (lo que usan las demás pruebas)', () {
      final a = Chat(_Api(), 's1');
      a.mensajes.add(m('1'));
      a.dispose();
      expect(Chat(_Api(), 's1').cargado, isFalse);
    });

    test('guarda solo las últimas N y descarta la más vieja', () {
      final cache = CacheDeChats(maximo: 2);
      for (final id in ['a', 'b', 'c']) {
        cache.guardar(id, [m(id)]);
      }
      expect(cache.de('a'), isNull);
      expect(cache.de('b'), isNotNull);
      expect(cache.de('c'), isNotNull);
      // Volver a guardar una la pasa a «más reciente».
      cache.guardar('b', [m('b2')]);
      cache.guardar('d', [m('d')]);
      expect(cache.de('c'), isNull);
      expect(cache.de('b'), isNotNull);
    });

    test('olvidar la vacía', () {
      final cache = CacheDeChats()..guardar('a', [m('a')]);
      cache.olvidar();
      expect(cache.de('a'), isNull);
    });
  });

  group('Registro de pedidos lentos', () {
    test('un pedido rápido no deja línea', () {
      Registro.instancia.anotarSiLento(
        'GET /api/state',
        const Duration(milliseconds: 400),
        2048,
      );
      expect(Registro.instancia.lineas, isEmpty);
    });

    test('uno lento anota duración y peso, sin parámetros de la ruta', () {
      Registro.instancia.anotarSiLento(
        'GET /api/state',
        const Duration(milliseconds: 3400),
        286455,
      );
      expect(
        Registro.instancia.lineas.single,
        endsWith('Lento: GET /api/state · 3,4 s · 280 KB'),
      );
    });
  });

  test('un servidor lento deja el pedido en el Registro, con el peso y sin los parámetros de la ruta', () async {
    final srv = await HttpServer.bind('127.0.0.1', 0);
    addTearDown(() => srv.close(force: true));
    srv.listen((req) async {
      await Future<void>.delayed(const Duration(milliseconds: 1100));
      req.response.write('{"ok":true}');
      await req.response.close();
    });
    final api = Api()..usarLocal('http://127.0.0.1:${srv.port}', 'T');
    await api.obtener('/api/dirs?path=/home/secreto/proyecto');
    final linea = Registro.instancia.lineas.single;
    expect(linea, contains('Lento: GET /api/dirs · 1,'));
    expect(linea, isNot(contains('secreto')));
  });
}
