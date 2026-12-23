import 'package:claude_manager_v3/api.dart';
import 'package:claude_manager_v3/chat.dart';
import 'package:claude_manager_v3/controlador.dart';
import 'package:claude_manager_v3/modelos.dart';
import 'package:claude_manager_v3/screens/atencion.dart';
import 'package:claude_manager_v3/screens/hoja_permiso.dart';
import 'package:claude_manager_v3/screens/sesion.dart';
import 'package:claude_manager_v3/textos.dart';
import 'package:claude_manager_v3/theme.dart';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';

class _Api extends Api {
  final enviados = <String>[];
  bool falla = false;

  @override
  Future<dynamic> enviar(String metodo, String ruta, [Object? cuerpo]) async {
    enviados.add('$metodo $ruta $cuerpo');
    if (falla) throw ApiError(500, 'roto');
    return null;
  }

  @override
  Future<dynamic> obtener(String ruta) async =>
      ruta == '/api/permissions' ? [] : {'sessions': []};
}

Sesion _ses() => Sesion(
  id: 's1',
  workspace: 'w',
  nombre: 'tester',
  perfil: 'work',
  cwd: '/x',
  tipo: 'claude',
  viva: true,
  estado: 'attention',
  detalle: '',
  esOrquestador: false,
);

Permiso _bash(String cmd) => Permiso(
  id: 'p1',
  sesion: 's1',
  herramienta: 'Bash',
  entrada: {'command': cmd},
  creado: 1,
);

Permiso _pregunta(List<Map<String, dynamic>> qs) => Permiso(
  id: 'q1',
  sesion: 's1',
  herramienta: 'AskUserQuestion',
  entrada: {'questions': qs},
  creado: 1,
);

final _unaPregunta = [
  {
    'question': '¿Dónde filtramos por fecha?',
    'header': 'Filtro',
    'multiSelect': false,
    'options': [
      {
        'label': 'En el navegador',
        'description': 'Rápido, pero carga todas las filas',
      },
      {'label': 'En el servidor', 'description': 'Más liviano'},
    ],
  },
];

Future<Controlador> _abrir(WidgetTester t, Permiso p, _Api api) async {
  final c = Controlador(api)
    ..estado = Estado(boot: 'b', workspaces: [], sesiones: [_ses()])
    ..permisos = [p]
    ..conectada = true;
  await t.pumpWidget(
    MaterialApp(
      theme: buildTheme(),
      home: Scaffold(body: Atencion(controlador: c)),
    ),
  );
  await t.tap(find.text(p.resumen));
  await t.pumpAndSettle();
  return c;
}

void main() {
  group('modelo', () {
    test('preguntas: se leen con opciones y multiselección', () {
      final q = _pregunta([
        {
          'question': 'Elegí',
          'header': 'H',
          'multiSelect': true,
          'options': [
            {'label': 'A', 'description': 'da'},
          ],
        },
      ]).preguntas.single;
      expect((q.pregunta, q.encabezado, q.multiple), ('Elegí', 'H', true));
      expect(q.opciones.single.etiqueta, 'A');
      expect(_bash('ls').preguntas, isEmpty);
    });

    test('el resumen de una pregunta es su texto', () {
      expect(_pregunta(_unaPregunta).resumen, '¿Dónde filtramos por fecha?');
    });

    test('detalleDeEntrada: comando tal cual, plan, o JSON con sangría', () {
      expect(detalleDeEntrada(_bash('cd x && ls\nmás')), 'cd x && ls\nmás');
      expect(
        detalleDeEntrada(
          Permiso(
            id: '1',
            sesion: 's',
            herramienta: 'ExitPlanMode',
            entrada: {'plan': '1. algo'},
            creado: 0,
          ),
        ),
        '1. algo',
      );
      expect(
        detalleDeEntrada(
          Permiso(
            id: '1',
            sesion: 's',
            herramienta: 'Edit',
            entrada: {'file_path': '/a'},
            creado: 0,
          ),
        ),
        contains('"file_path": "/a"'),
      );
    });
  });

  group('detalle de un permiso', () {
    testWidgets(
      'tocar la fila abre el comando completo, con la sesión y la herramienta',
      (t) async {
        await _abrir(t, _bash('cd /x && dotnet test --filter Curador'), _Api());
        expect(
          find.text('cd /x && dotnet test --filter Curador'),
          findsNWidgets(2),
        ); // la fila y la hoja
        expect(find.text('tester ${T.pidePermisoTitulo}'), findsOneWidget);
      },
    );

    testWidgets('Aprobar manda allow y cierra la hoja', (t) async {
      final api = _Api();
      final c = await _abrir(t, _bash('ls'), api);
      await t.tap(find.text(T.aprobar));
      await t.pumpAndSettle();
      expect(api.enviados.single, 'POST /api/permissions/p1 {decision: allow}');
      expect(find.text(T.aprobar), findsNothing);
      expect(c.permisos, isEmpty);
    });

    testWidgets('Rechazar manda deny', (t) async {
      final api = _Api();
      await _abrir(t, _bash('ls'), api);
      await t.tap(find.text(T.rechazar).last);
      await t.pumpAndSettle();
      expect(api.enviados.single, 'POST /api/permissions/p1 {decision: deny}');
    });

    testWidgets('si falla, avisa y la hoja sigue abierta', (t) async {
      final api = _Api()..falla = true;
      await _abrir(t, _bash('ls'), api);
      await t.tap(find.text(T.aprobar));
      await t.pumpAndSettle();
      expect(find.text(T.noSePudoDecidir), findsOneWidget);
      expect(find.text(T.aprobar), findsOneWidget);
    });
  });

  group('pregunta de Claude', () {
    testWidgets(
      'muestra la pregunta y sus opciones; Responder espera una elección',
      (t) async {
        await _abrir(t, _pregunta(_unaPregunta), _Api());
        expect(find.text(T.teHacePregunta), findsOneWidget);
        expect(find.text('En el navegador'), findsOneWidget);
        expect(find.text('Rápido, pero carga todas las filas'), findsOneWidget);
        expect(find.text(T.otraRespuesta), findsOneWidget);
        expect(
          t
              .widget<FilledButton>(
                find.widgetWithText(FilledButton, T.responder),
              )
              .onPressed,
          isNull,
        );
      },
    );

    testWidgets(
      'elegir una opción y Responder manda allow con la respuesta por el texto de la pregunta',
      (t) async {
        final api = _Api();
        final c = await _abrir(t, _pregunta(_unaPregunta), api);
        await t.tap(find.text('En el servidor'));
        await t.pump();
        await t.tap(find.widgetWithText(FilledButton, T.responder));
        await t.pumpAndSettle();
        expect(
          api.enviados.single,
          'POST /api/permissions/q1 {decision: allow, answers: {¿Dónde filtramos por fecha?: En el servidor}}',
        );
        expect(c.permisos, isEmpty);
      },
    );

    testWidgets('«Otra respuesta» manda el texto libre', (t) async {
      final api = _Api();
      await _abrir(t, _pregunta(_unaPregunta), api);
      await t.tap(find.text(T.otraRespuesta));
      await t.pump();
      await t.enterText(find.byType(TextField), 'Hacelo en la base');
      await t.pump();
      await t.tap(find.widgetWithText(FilledButton, T.responder));
      await t.pumpAndSettle();
      expect(api.enviados.single, contains('Hacelo en la base'));
    });

    testWidgets('selección múltiple: junta las etiquetas con coma', (t) async {
      final api = _Api();
      await _abrir(
        t,
        _pregunta([
          {
            'question': '¿Qué incluimos?',
            'multiSelect': true,
            'options': [
              {'label': 'Tests', 'description': ''},
              {'label': 'Docs', 'description': ''},
            ],
          },
        ]),
        api,
      );
      await t.tap(find.text('Tests'));
      await t.tap(find.text('Docs'));
      await t.pump();
      await t.tap(find.widgetWithText(FilledButton, T.responder));
      await t.pumpAndSettle();
      expect(api.enviados.single, contains('¿Qué incluimos?: Tests, Docs'));
    });

    testWidgets('varias preguntas: hay que contestar todas', (t) async {
      final api = _Api();
      await _abrir(
        t,
        _pregunta([
          ..._unaPregunta,
          {
            'question': '¿Y los tests?',
            'options': [
              {'label': 'Sí', 'description': ''},
            ],
          },
        ]),
        api,
      );
      await t.tap(find.text('En el navegador'));
      await t.pump();
      expect(
        t
            .widget<FilledButton>(
              find.widgetWithText(FilledButton, T.responder),
            )
            .onPressed,
        isNull,
      );
      await t.tap(find.text('Sí'));
      await t.pump();
      await t.tap(find.widgetWithText(FilledButton, T.responder));
      await t.pumpAndSettle();
      expect(api.enviados.single, contains('¿Y los tests?: Sí'));
    });

    testWidgets('«Después» cierra sin mandar nada', (t) async {
      final api = _Api();
      final c = await _abrir(t, _pregunta(_unaPregunta), api);
      await t.tap(find.text(T.despues));
      await t.pumpAndSettle();
      expect(api.enviados, isEmpty);
      expect(c.permisos, isNotEmpty);
    });
  });

  group('aviso dentro del chat', () {
    testWidgets(
      'si la sesión tiene un pedido abierto lo avisa y «Ver» abre la hoja',
      (t) async {
        final api = _Api();
        final c = Controlador(api)
          ..estado = Estado(boot: 'b', workspaces: [], sesiones: [_ses()])
          ..permisos = [_bash('npm test')];
        final chat = _ChatQuieto(api, 's1');
        await t.pumpWidget(
          MaterialApp(
            theme: buildTheme(),
            home: Scaffold(
              body: VistaChat(chat: chat, controlador: c, sesionId: 's1'),
            ),
          ),
        );
        await t.pump();
        expect(find.text(T.claudeEspera), findsOneWidget);
        await t.tap(find.text(T.verPedido));
        await t.pumpAndSettle();
        expect(find.text('npm test'), findsOneWidget);
        expect(find.text(T.aprobar), findsOneWidget);
      },
    );
  });
}

class _ChatQuieto extends Chat {
  _ChatQuieto(super.api, super.id) {
    cargado = true;
    conectado = true;
  }

  @override
  Future<void> iniciar() async {}
}
