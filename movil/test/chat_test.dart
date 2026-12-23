import 'dart:convert';
import 'dart:io';

import 'package:claude_manager_v3/api.dart';
import 'package:claude_manager_v3/chat.dart';
import 'package:claude_manager_v3/controlador.dart';
import 'package:claude_manager_v3/modelos.dart';
import 'package:claude_manager_v3/screens/sesion.dart';
import 'package:claude_manager_v3/textos.dart';
import 'package:claude_manager_v3/theme.dart';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';

/// Servidor falso del chat: guarda lo que le manda la app y deja que cada prueba le empuje mensajes.
class _Falso {
  late HttpServer srv;
  final sockets = <WebSocket>[];
  final recibidos = <Map<String, dynamic>>[];
  String? ruta;
  String? cookie;
  String? origin;

  Future<String> iniciar() async {
    srv = await HttpServer.bind('127.0.0.1', 0);
    srv.listen((req) async {
      ruta = req.uri.path;
      cookie = req.headers.value(HttpHeaders.cookieHeader);
      origin = req.headers.value('Origin');
      final ws = await WebSocketTransformer.upgrade(req);
      sockets.add(ws);
      ws.listen(
        (m) => recibidos.add(jsonDecode(m as String) as Map<String, dynamic>),
      );
    });
    return 'http://127.0.0.1:${srv.port}';
  }

  void empujar(Map<String, dynamic> m) => sockets.last.add(jsonEncode(m));

  Future<void> cerrar() async {
    for (final s in sockets) {
      await s.close();
    }
    await srv.close(force: true);
  }
}

Map<String, dynamic> _item(
  String id,
  String rol,
  String texto, {
  String nombre = '',
}) => {
  'id': id,
  'role': rol,
  'text': texto,
  if (nombre.isNotEmpty) 'name': nombre,
};

Future<void> _esperar(bool Function() cond) async {
  for (var i = 0; i < 100; i++) {
    if (cond()) return;
    await Future<void>.delayed(const Duration(milliseconds: 30));
  }
  fail('no pasó lo esperado a tiempo');
}

void main() {
  late _Falso falso;
  late Api api;
  late Chat chat;

  setUp(() async {
    falso = _Falso();
    api = Api()..usarLocal(await falso.iniciar(), 'T');
    chat = Chat(api, 's1', esperaBase: const Duration(milliseconds: 40));
  });
  tearDown(() async {
    chat.dispose();
    await falso.cerrar();
  });

  Future<void> conectar() async {
    await chat.iniciar();
    await _esperar(() => falso.sockets.isNotEmpty && chat.conectado);
  }

  group('Confirmación de lo enviado', () {
    test(
      'al enviar queda «enviando» y desaparece cuando la PC lo registra',
      () async {
        await conectar();
        chat.enviar('  hola claude  ');
        expect(chat.enEnvio.single.texto, 'hola claude');
        expect(chat.enEnvio.single.sinConfirmar, isFalse);
        await _esperar(() => falso.recibidos.isNotEmpty);
        falso.empujar({
          't': 'add',
          'items': [_item('9', 'user', 'hola claude')],
        });
        await _esperar(() => chat.enEnvio.isEmpty);
        expect(chat.mensajes.single.texto, 'hola claude');
      },
    );

    test('un texto largo que Claude Code guarda envuelto en <pasted_content> también se confirma', () async {
      await conectar();
      chat.enviar(
        'Ana, gracias.\n\nTe dejo comentarios antes de que se mergee.',
      );
      falso.empujar({
        't': 'add',
        'items': [
          _item(
            '7',
            'user',
            '\n\n<pasted_content id="f421">\nAna, gracias.\nTe dejo comentarios  antes de que se mergee.\n</pasted_content>\n',
          ),
        ],
      });
      await _esperar(() => chat.enEnvio.isEmpty);
    });

    test('el eco de otro mensaje no confirma el que sigue pendiente', () async {
      await conectar();
      chat
        ..enviar('uno')
        ..enviar('dos');
      falso.empujar({
        't': 'add',
        'items': [_item('1', 'user', 'dos')],
      });
      await _esperar(() => chat.enEnvio.length == 1);
      expect(chat.enEnvio.single.texto, 'uno');
    });

    test('si la sesión no deja escribir, se marca sin confirmar enseguida y con el motivo', () async {
      await conectar();
      chat.enviar('hola');
      falso.empujar({
        't': 'blocked',
        'reason': 'Claude tiene un diálogo abierto',
      });
      await _esperar(() => chat.enEnvio.single.sinConfirmar);
      expect(chat.enEnvio.single.motivo, 'Claude tiene un diálogo abierto');
    });

    test(
      'si no aparece en el plazo, queda sin confirmar y se puede descartar',
      () async {
        final corto = Chat(
          api,
          's1',
          plazoConfirmacion: const Duration(milliseconds: 80),
        );
        addTearDown(corto.dispose);
        corto.marcarEnviando('perdido');
        expect(corto.enEnvio.single.sinConfirmar, isFalse);
        await _esperar(() => corto.enEnvio.single.sinConfirmar);
        corto.descartarEnviado(0);
        expect(corto.enEnvio, isEmpty);
      },
    );

    test('un mensaje sin confirmar se puede reintentar (sale otra vez, sin duplicarse) o recuperar para editarlo', () async {
      await conectar();
      chat.marcarEnviando('perdido');
      chat.enEnvio.single.sinConfirmar = true;
      expect(chat.tomarEnviado(0), 'perdido');
      expect(chat.enEnvio, isEmpty, reason: 'al editarlo sale de la lista');
      expect(chat.tomarEnviado(0), isNull, reason: 'índice fuera de rango');

      chat.marcarEnviando('otro');
      chat.enEnvio.single.sinConfirmar = true;
      expect(chat.reintentarEnviado(0), isTrue);
      expect(
        chat.enEnvio,
        hasLength(1),
        reason: 'el viejo se quita y entra el nuevo',
      );
      expect(chat.enEnvio.single.sinConfirmar, isFalse);
    });

    test('con la sesión trabajando, sin confirmar es «en cola» y no un error; al quedar quieta sí avisa', () async {
      var ocupada = true;
      final c = Chat(
        api,
        's1',
        plazoConfirmacion: const Duration(milliseconds: 60),
      )..sesionOcupada = () => ocupada;
      addTearDown(c.dispose);
      c.marcarEnviando('Cmo vas');
      await _esperar(() => c.enEnvio.single.enCola);
      await Future<void>.delayed(const Duration(milliseconds: 200));
      expect(
        c.enEnvio.single.sinConfirmar,
        isFalse,
        reason: 'sigue en la cola de Claude: no es un fallo',
      );
      ocupada = false;
      await _esperar(() => c.enEnvio.single.sinConfirmar);
      expect(c.enEnvio.single.enCola, isFalse);
    });

    test(
      'lo que sale de la cola al reconectar también espera confirmación',
      () async {
        chat.enviar('desde la cola');
        await conectar();
        await _esperar(() => chat.enEnvio.length == 1);
        expect(chat.enEnvio.single.texto, 'desde la cola');
      },
    );
  });

  group('Cola sin conexión', () {
    test(
      'sin conexión el mensaje queda en la cola y sale en orden al conectar',
      () async {
        expect(chat.enviar('uno'), isTrue);
        expect(chat.enviar('  dos  '), isTrue);
        expect(chat.enviar('   '), isFalse);
        expect(chat.pendientes, ['uno', 'dos']);
        await conectar();
        await _esperar(() => falso.recibidos.length == 2);
        expect(falso.recibidos.map((m) => m['text']), ['uno', 'dos']);
        expect(falso.recibidos.every((m) => m['t'] == 'send'), isTrue);
        expect(chat.pendientes, isEmpty);
      },
    );

    test('un mensaje descartado no sale', () async {
      chat
        ..enviar('queda')
        ..enviar('se descarta')
        ..descartar(1)
        ..descartar(7);
      await conectar();
      await _esperar(() => falso.recibidos.isNotEmpty);
      await Future<void>.delayed(const Duration(milliseconds: 100));
      expect(falso.recibidos.map((m) => m['text']), ['queda']);
    });

    test('«ya» manda now:true al servidor; sin «ya» no lo manda', () async {
      await conectar();
      chat
        ..enviar('común')
        ..enviar('urgente', ya: true);
      await _esperar(() => falso.recibidos.length == 2);
      expect(falso.recibidos[0].containsKey('now'), isFalse);
      expect(falso.recibidos[1]['now'], isTrue);
    });

    test('con conexión se manda directo y no pasa por la cola', () async {
      await conectar();
      chat.enviar('directo');
      await _esperar(() => falso.recibidos.isNotEmpty);
      expect(chat.pendientes, isEmpty);
    });

    test(
      'las teclas de control no se encolan: una interrupción tardía haría daño',
      () {
        expect(chat.tecla('esc'), isFalse);
        expect(chat.pendientes, isEmpty);
      },
    );

    test('si se corta y se escribe, sale al reconectar', () async {
      await conectar();
      await falso.sockets.last.close();
      await _esperar(() => !chat.conectado);
      chat.enviar('durante el corte');
      expect(chat.pendientes, ['durante el corte']);
      await _esperar(() => chat.conectado && chat.pendientes.isEmpty);
      await _esperar(
        () => falso.recibidos.any((m) => m['text'] == 'durante el corte'),
      );
    });
  });

  group('Chat', () {
    test(
      'se conecta a la ruta de la sesión con la cookie y el Origin',
      () async {
        await conectar();
        expect(falso.ruta, '/ws/chat/s1');
        expect(falso.cookie, 'cpm3=T');
        expect(falso.origin, api.base);
      },
    );

    test('reset trae el historial; add suma y no repite ids', () async {
      await conectar();
      falso.empujar({
        't': 'reset',
        'items': [
          _item('1', 'user', 'hola'),
          _item('2:0', 'assistant', 'qué tal'),
        ],
      });
      await _esperar(() => chat.mensajes.length == 2);
      falso.empujar({
        't': 'add',
        'items': [
          _item('2:0', 'assistant', 'qué tal'),
          _item('3:0', 'tool', 'ls', nombre: 'Bash'),
        ],
      });
      await _esperar(() => chat.mensajes.length == 3);
      expect(chat.mensajes.map((m) => m.id), ['1', '2:0', '3:0']);
      expect(chat.mensajes.last.herramienta, 'Bash');
      expect(chat.cargado, isTrue);
    });

    test('wait: todavía no hay conversación', () async {
      await conectar();
      falso.empujar({'t': 'wait'});
      await _esperar(() => chat.esperando);
      expect(chat.mensajes, isEmpty);
      expect(chat.cargado, isTrue);
    });

    test('un reset nuevo (por /clear) reemplaza todo', () async {
      await conectar();
      falso.empujar({
        't': 'reset',
        'items': [_item('1', 'user', 'viejo')],
      });
      await _esperar(() => chat.mensajes.length == 1);
      falso.empujar({
        't': 'reset',
        'items': [_item('9', 'user', 'nuevo')],
      });
      await _esperar(() => chat.mensajes.first.id == '9');
      expect(chat.mensajes.length, 1);
    });

    test(
      'enviar manda send con el texto recortado; vacío no manda nada',
      () async {
        await conectar();
        expect(chat.enviar('  hola  '), isTrue);
        expect(chat.enviar('   '), isFalse);
        await _esperar(() => falso.recibidos.isNotEmpty);
        expect(falso.recibidos.single, {'t': 'send', 'text': 'hola'});
      },
    );

    test('tecla manda key', () async {
      await conectar();
      expect(chat.tecla('esc'), isTrue);
      await _esperar(() => falso.recibidos.isNotEmpty);
      expect(falso.recibidos.single, {'t': 'key', 'k': 'esc'});
    });

    test('blocked guarda el motivo y el siguiente envío lo limpia', () async {
      await conectar();
      falso.empujar({'t': 'blocked', 'reason': 'Claude está en un diálogo'});
      await _esperar(() => chat.bloqueo != null);
      expect(chat.bloqueo, 'Claude está en un diálogo');
      chat.enviar('otra vez');
      expect(chat.bloqueo, isNull);
    });

    test('mensajes que no entiende se ignoran sin romper', () async {
      await conectar();
      falso.sockets.last.add('esto no es json');
      falso.empujar({'t': 'algoNuevo'});
      falso.empujar({
        't': 'reset',
        'items': [_item('1', 'user', 'ok')],
      });
      await _esperar(() => chat.mensajes.length == 1);
    });

    test('si se corta, reconecta sola', () async {
      await conectar();
      await falso.sockets.first.close();
      await _esperar(() => falso.sockets.length == 2 && chat.conectado);
    });
  });

  group('Pantalla de la sesión', () {
    final sesion = Sesion(
      id: 's1',
      workspace: 'w',
      nombre: 'app-demo',
      perfil: 'work',
      cwd: '',
      tipo: 'claude',
      viva: true,
      estado: 'idle',
      detalle: '',
      esOrquestador: false,
    );

    Future<_SinRed> abrir(WidgetTester t, {String estado = 'idle'}) async {
      final c = Controlador(api)
        ..estado = Estado(
          boot: 'b',
          workspaces: [Workspace(id: 'w', nombre: 'Acme', color: '')],
          sesiones: [
            Sesion(
              id: 's1',
              workspace: 'w',
              nombre: 'app-demo',
              perfil: 'work',
              cwd: '',
              tipo: 'claude',
              viva: true,
              estado: estado,
              detalle: '',
              esOrquestador: false,
            ),
          ],
        );
      final ch = _SinRed(api, 's1');
      await t.pumpWidget(
        MaterialApp(
          theme: buildTheme(),
          home: PantallaSesion(
            api: api,
            controlador: c,
            sesion: sesion,
            chatDe: (_, _) => ch,
          ),
        ),
      );
      return ch;
    }

    testWidgets('muestra nombre, workspace y las cuatro pestañas', (t) async {
      await abrir(t);
      expect(find.text('app-demo'), findsOneWidget);
      expect(find.text('Acme'), findsOneWidget);
      for (final x in [T.tabChat, T.tabArchivos, T.tabGit, T.tabHistorial]) {
        expect(find.text(x), findsOneWidget);
      }
    });

    testWidgets('dibuja mensajes tuyos, de Claude y herramientas', (t) async {
      final ch = await abrir(t);
      ch
        ..cargado = true
        ..conectado = true
        ..mensajes.addAll([
          Mensaje(id: '1', rol: 'user', texto: 'hacé un test'),
          Mensaje(
            id: '2',
            rol: 'assistant',
            texto: 'Listo, **agregué** el test',
          ),
          Mensaje(
            id: '3',
            rol: 'tool',
            texto: 'dotnet test',
            herramienta: 'Bash',
          ),
        ]);
      await t.pumpWidget(
        MaterialApp(
          theme: buildTheme(),
          home: PantallaSesion(
            api: api,
            controlador: Controlador(api),
            sesion: sesion,
            chatDe: (_, _) => ch,
          ),
        ),
      );
      await t.pump();
      expect(find.text('hacé un test'), findsOneWidget);
      expect(find.textContaining('agregué'), findsOneWidget);
      expect(find.text('Bash'), findsOneWidget);
    });

    testWidgets('enviar: manda el texto y vacía la caja', (t) async {
      final ch = await abrir(t);
      ch
        ..cargado = true
        ..conectado = true
        ..enviable = true;
      await t.pump();
      await t.enterText(find.byType(TextField), 'seguí');
      await t.tap(find.byTooltip(T.enviar));
      await t.pump();
      expect(ch.enviados, ['seguí']);
      expect(find.text('seguí'), findsNothing);
    });

    testWidgets(
      'sin conexión el mensaje queda como pendiente y se puede descartar',
      (t) async {
        final ch = await abrir(t);
        ch.cargado = true;
        await t.pump();
        await t.enterText(find.byType(TextField), 'no se pierde');
        await t.tap(find.byTooltip(T.enviar));
        await t.pump();
        expect(find.text(T.seEnviaAlReconectar), findsOneWidget);
        expect(
          find.text('no se pierde'),
          findsOneWidget,
        ); // en la burbuja pendiente
        await t.tap(find.byTooltip(T.descartar));
        await t.pump();
        expect(find.text(T.seEnviaAlReconectar), findsNothing);
      },
    );

    testWidgets(
      'un mensaje recién enviado se ve como «Enviando…» al instante',
      (t) async {
        final ch = await abrir(t);
        ch.cargado = true;
        ch.marcarEnviando('mirá esto');
        await t.pump();
        expect(find.text(T.enviando), findsOneWidget);
        expect(find.text('mirá esto'), findsOneWidget);
        ch.enEnvio.single.sinConfirmar = true;
        ch.notifyListeners();
        await t.pump();
        expect(find.text(T.sinConfirmar), findsOneWidget);
        await t.tap(find.byTooltip(T.descartar));
        await t.pump();
        expect(find.text('mirá esto'), findsNothing);
      },
    );

    testWidgets('«Detener» no aparece si la sesión no está trabajando', (
      t,
    ) async {
      await abrir(t);
      expect(find.byTooltip(T.detener), findsNothing);
    });

    testWidgets(
      'trabajando: el botón de enviar pasa a «Enviar ya» y hay otro visible para dejarlo en cola',
      (t) async {
        final ch = await abrir(t, estado: 'working');
        ch.enviable = true;
        await t.pump();
        await t.enterText(find.byType(TextField).last, 'urgente');
        await t.pump();
        await t.tap(find.byTooltip(T.enviarYa));
        await t.pump();
        expect(ch.enviadosYa, ['urgente']);
        expect(ch.enviados, isEmpty);

        await t.enterText(find.byType(TextField).last, 'cuando puedas');
        await t.pump();
        await t.tap(find.byTooltip(T.dejarEnCola));
        await t.pump();
        expect(ch.enviados, ['cuando puedas']);
      },
    );

    testWidgets('quieta: el botón es el de enviar común', (t) async {
      final ch = await abrir(t);
      ch.enviable = true;
      await t.pump();
      expect(find.byTooltip(T.enviarYa), findsNothing);
      await t.enterText(find.byType(TextField).last, 'normal');
      await t.pump();
      await t.tap(find.byTooltip(T.enviar));
      await t.pump();
      expect(ch.enviados, ['normal']);
      expect(ch.enviadosYa, isEmpty);
    });

    testWidgets(
      'interrumpir ya no está junto a «Enviar»: sale del menú ⋮ y manda esc',
      (t) async {
        // Pantalla alta: el menú es una hoja larga y «Interrumpir» queda fuera del área visible en la de prueba por defecto.
        t.view.physicalSize = const Size(900, 2400);
        t.view.devicePixelRatio = 2;
        addTearDown(t.view.reset);
        final ch = await abrir(t, estado: 'working');
        await t.pump();
        expect(find.byTooltip(T.detener), findsNothing);
        await t.tap(find.byTooltip(T.mas));
        // Con la sesión trabajando hay una animación que no termina: se avanza un rato en vez de esperar a que se asiente.
        // El primer cuadro solo arranca la animación de la hoja; el segundo la completa.
        await t.pump();
        await t.pump(const Duration(seconds: 1));
        await t.tap(find.text(T.menuInterrumpir));
        await t.pump(const Duration(seconds: 1));
        expect(ch.teclas, ['esc']);
      },
    );
  });
}

/// Chat que no sale a la red: guarda lo que la pantalla le pide.
class _SinRed extends Chat {
  _SinRed(super.api, super.sesionId);

  bool enviable = false;
  final enviados = <String>[];
  final enviadosYa = <String>[];
  final teclas = <String>[];

  @override
  Future<void> iniciar() async {}

  @override
  bool enviar(String texto, {bool ya = false}) {
    if (!enviable) {
      return super.enviar(texto, ya: ya); // sin conexión: la cola real
    }
    (ya ? enviadosYa : enviados).add(texto);
    return true;
  }

  @override
  bool tecla(String k) {
    teclas.add(k);
    return true;
  }
}
