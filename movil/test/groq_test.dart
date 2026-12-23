import 'dart:convert';
import 'dart:io';

import 'package:claude_manager_v3/api.dart';
import 'package:claude_manager_v3/dictado.dart';
import 'package:claude_manager_v3/groq.dart';
import 'package:claude_manager_v3/registro.dart';
import 'package:flutter_test/flutter_test.dart';

class _Clave implements AlmacenClave {
  String? valor;
  @override
  Future<String?> leer() async => valor;
  @override
  Future<void> guardar(String c) async => valor = c;
  @override
  Future<void> borrar() async => valor = null;
}

class _Grabadora implements Grabadora {
  @override
  Future<bool> permiso() async => true;
  @override
  Future<void> iniciar() async {}
  @override
  Future<List<int>?> detener() async => [1, 2, 3, 4];
  @override
  Future<void> cancelar() async {}
  @override
  Future<void> liberar() async {}
}

/// Groq falso y PC falsa en el mismo servidor: guarda lo recibido y contesta lo que se le pida.
class _Servidor {
  late HttpServer srv;
  final pedidos = <String>[];
  String? auth;
  String cuerpo = '';
  int statusGroq = 200;
  String textoGroq = ' hola desde groq ';
  Duration demora = Duration.zero;

  String get url => 'http://127.0.0.1:${srv.port}';

  Future<void> iniciar() async {
    srv = await HttpServer.bind('127.0.0.1', 0);
    srv.listen((req) async {
      pedidos.add('${req.method} ${req.uri.path}');
      auth = req.headers.value('authorization');
      final b = <int>[];
      await for (final c in req) {
        b.addAll(c);
      }
      cuerpo = latin1.decode(b);
      final r = req.response;
      if (req.uri.path == '/openai/v1/audio/transcriptions') {
        await Future<void>.delayed(demora);
        r.headers.set('x-ratelimit-limit-requests', '2000');
        r.headers.set('x-ratelimit-remaining-requests', '1999');
        r.statusCode = statusGroq;
        r.write(statusGroq == 200 ? jsonEncode({'text': textoGroq}) : 'x');
      } else if (req.uri.path == '/openai/v1/models') {
        r.statusCode = statusGroq;
      } else if (req.uri.path == '/api/transcribe') {
        r.write(jsonEncode({'text': 'hola desde la pc'}));
      } else {
        r.statusCode = 204;
      }
      await r.close();
    });
  }
}

void main() {
  late _Servidor s;
  late _Clave clave;
  late Groq groq;

  setUp(() async {
    s = _Servidor();
    await s.iniciar();
    clave = _Clave()..valor = 'gsk_SECRETA123';
    groq = Groq(
      almacen: clave,
      base: '${s.url}/openai/v1',
      espera: const Duration(milliseconds: 400),
    );
    Registro.instancia.borrar();
  });
  tearDown(() => s.srv.close(force: true));

  test(
    'transcribe: manda modelo, idioma, audio y la clave como Bearer',
    () async {
      final t = await groq.transcribir([1, 2, 3, 4]);
      expect(t, 'hola desde groq');
      expect(s.auth, 'Bearer gsk_SECRETA123');
      expect(s.cuerpo, contains('whisper-large-v3-turbo'));
      expect(s.cuerpo, contains('name="language"\r\n\r\nes'));
      expect(s.cuerpo, contains('filename="dictado.m4a"'));
    },
  );

  test('el cupo sale de las cabeceras de Groq', () async {
    expect(groq.cupo, isNull);
    await groq.transcribir([1, 2, 3, 4]);
    expect(groq.cupo!.limite, 2000);
    expect(groq.cupo!.restantes, 1999);
    expect(groq.cupo!.fraccion, closeTo(0.9995, 0.0001));
  });

  test(
    'las cabeceras de cupo quedan en el Registro, con el código de respuesta',
    () async {
      await groq.transcribir([1, 2, 3, 4]);
      final linea = Registro.instancia.lineas.lastWhere(
        (l) => l.contains('Groq 200:'),
      );
      expect(linea, contains('remaining-requests=1999'));
      expect(linea, contains('limit-requests=2000'));
    },
  );

  test('manda la pista de vocabulario como prompt', () async {
    await groq.transcribir([1, 2, 3, 4]);
    expect(s.cuerpo, contains('name="prompt"'));
    expect(s.cuerpo, contains('Tailscale'));
  });

  test(
    'si Whisper devuelve la pista tal cual (silencio), no es dictado',
    () async {
      s.textoGroq = Groq.vocabularioPorDefecto;
      expect(await groq.transcribir([1, 2, 3, 4]), '');
    },
  );

  test('la clave nunca aparece en el Registro', () async {
    s.statusGroq = 401;
    await expectLater(groq.transcribir([1]), throwsA(isA<GroqFallo>()));
    await groq.transcribir([1]).catchError((_) => '');
    s.statusGroq = 200;
    await groq.transcribir([1]);
    expect(Registro.instancia.lineas.join('\n'), isNot(contains('SECRETA')));
    expect(
      Registro.limpiar('Authorization: Bearer gsk_SECRETA123 y gsk_OTRA9'),
      isNot(contains('SECRETA')),
    );
  });

  test('401 marca clave inválida; 429 es límite', () async {
    s.statusGroq = 401;
    try {
      await groq.transcribir([1]);
      fail('debía fallar');
    } on GroqFallo catch (e) {
      expect(e.claveInvalida, isTrue);
    }
    s.statusGroq = 429;
    try {
      await groq.transcribir([1]);
      fail('debía fallar');
    } on GroqFallo catch (e) {
      expect(e.motivo, contains('límite'));
    }
  });

  test('sin clave no llama a Groq', () async {
    clave.valor = null;
    await expectLater(groq.transcribir([1]), throwsA(isA<GroqFallo>()));
    expect(s.pedidos, isEmpty);
  });

  test('verificar: ok, rechazada y sin clave', () async {
    expect(await groq.verificar(), isNull);
    s.statusGroq = 401;
    expect(await groq.verificar(), contains('rechaz'));
    clave.valor = null;
    expect(await groq.verificar(), contains('No hay clave'));
  });

  group('Dictado con Groq', () {
    late Api api;
    setUp(() => api = Api()..usarLocal(s.url, 'T'));

    Future<Dictado> dictar() async {
      final d = Dictado(api, _Grabadora(), groq: groq);
      await d.iniciar();
      await Future<void>.delayed(const Duration(milliseconds: 700));
      await d.detener();
      return d;
    }

    test('con clave: va directo a Groq y no toca la PC', () async {
      final d = await dictar();
      expect(d.texto, 'hola desde groq');
      expect(d.motor, 'Groq');
      expect(s.pedidos, isNot(contains('POST /api/transcribe')));
      d.dispose();
    });

    test('Groq falla (429): cae a la PC', () async {
      s.statusGroq = 429;
      final d = await dictar();
      expect(d.texto, 'hola desde la pc');
      expect(d.motor, 'PC');
      expect(Registro.instancia.lineas.join('\n'), contains('se usa la PC'));
      d.dispose();
    });

    test('Groq no contesta a tiempo: cae a la PC', () async {
      s.demora = const Duration(seconds: 2);
      final d = await dictar();
      expect(d.motor, 'PC');
      d.dispose();
    });

    test('con el interruptor apagado va por la PC aunque haya clave', () async {
      groq.activa = false;
      final d = await dictar();
      expect(d.motor, 'PC');
      expect(
        s.pedidos,
        isNot(contains('POST /openai/v1/audio/transcriptions')),
      );
      d.dispose();
    });

    test('sin clave: va por la PC como antes', () async {
      clave.valor = null;
      final d = await dictar();
      expect(d.motor, 'PC');
      expect(
        s.pedidos,
        isNot(contains('POST /openai/v1/audio/transcriptions')),
      );
      d.dispose();
    });
  });
}
