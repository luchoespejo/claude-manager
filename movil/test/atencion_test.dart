import 'package:claude_manager_v3/api.dart';
import 'package:claude_manager_v3/controlador.dart';
import 'package:claude_manager_v3/modelos.dart';
import 'package:claude_manager_v3/modelos_orq.dart';
import 'package:claude_manager_v3/screens/atencion.dart';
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

Sesion _ses(
  String id,
  String estado, {
  bool orq = false,
  String tipo = 'claude',
  Duration? hace,
  bool viva = true,
}) => Sesion(
  id: id,
  workspace: 'w',
  nombre: 'n-$id',
  perfil: 'work',
  cwd: '',
  tipo: tipo,
  viva: viva,
  estado: estado,
  detalle: 'detalle-$id',
  esOrquestador: orq,
  movimiento: hace == null ? null : DateTime.now().subtract(hace),
);

Permiso _perm(String id, String tool, Map<String, dynamic> input) =>
    Permiso(id: id, sesion: 's1', herramienta: tool, entrada: input, creado: 1);

Future<Controlador> _abrir(
  WidgetTester t, {
  List<Sesion> sesiones = const [],
  List<Permiso> permisos = const [],
  _Api? api,
}) async {
  final c = Controlador(api ?? _Api())
    ..estado = Estado(
      boot: 'b',
      workspaces: [Workspace(id: 'w', nombre: 'Acme', color: '')],
      sesiones: sesiones,
    )
    ..permisos = permisos
    ..conectada = true;
  await t.pumpWidget(
    MaterialApp(
      theme: buildTheme(),
      home: Scaffold(body: Atencion(controlador: c)),
    ),
  );
  return c;
}

void main() {
  testWidgets('sin conexión no dice «todo tranquilo»: muestra el error y Reintentar', (t) async {
    final c = await _abrir(t);
    c
      ..conectada = false
      ..error = 'caída'
      ..notifyListeners();
    await t.pump();
    expect(find.text(T.todoTranquilo), findsNothing);
    expect(find.text(T.sinConexionDetalle), findsOneWidget);
    expect(find.byKey(const Key('reintentar')), findsOneWidget);
  });

  testWidgets('el permiso muestra el comando completo y los botones rotulados antes de aprobar', (t) async {
    await _abrir(
      t,
      sesiones: [_ses('s1', 'attention')],
      permisos: [
        _perm('p1', 'Bash', {'command': 'rm -rf build && git clean -fdx'}),
      ],
    );
    expect(find.text('rm -rf build && git clean -fdx'), findsOneWidget);
    for (final k in ['permiso-permitir', 'permiso-rechazar']) {
      expect(t.getSize(find.byKey(Key(k))).height, greaterThanOrEqualTo(48));
    }
  });

  testWidgets('sin nada pendiente dice que está todo tranquilo', (t) async {
    await _abrir(t);
    expect(find.text(T.todoTranquilo), findsOneWidget);
  });

  testWidgets(
    'agrupa: permisos, esperan respuesta y trabajando; deja afuera shells y orquestadores',
    (t) async {
      await _abrir(
        t,
        sesiones: [
          _ses('s1', 'attention'),
          _ses('s2', 'attention'),
          _ses('s3', 'working'),
          _ses('s4', 'working', orq: true),
          _ses('s5', 'working', tipo: 'shell'),
        ],
        permisos: [
          _perm('p1', 'Bash', {'command': 'dotnet test'}),
        ],
      );
      // Dos bloques: lo que necesita a la persona y lo que está en curso.
      expect(find.text(T.necesitanAtencion), findsOneWidget);
      expect(find.text('dotnet test'), findsOneWidget);
      // s1 ya tiene un permiso: no se repite como sesión que espera
      expect(find.text('n-s2'), findsOneWidget);
      expect(find.text(T.enCurso), findsOneWidget);
      expect(find.text('n-s3'), findsOneWidget);
      expect(find.text('n-s4'), findsNothing);
      expect(find.text('n-s5'), findsNothing);
    },
  );

  testWidgets(
    'en curso suma las quietas con movimiento reciente y deja las dormidas',
    (t) async {
      await _abrir(
        t,
        sesiones: [
          _ses('w1', 'working'),
          _ses('r1', 'idle', hace: const Duration(minutes: 25)),
          _ses('r2', 'done', hace: const Duration(hours: 3)),
          _ses('v1', 'idle', hace: const Duration(hours: 9)),
          _ses('n1', 'idle'),
          _ses('m1', 'idle', hace: const Duration(minutes: 5), viva: false),
        ],
      );
      expect(find.text(T.necesitanAtencion), findsNothing);
      expect(find.text(T.enCurso), findsOneWidget);
      expect(find.text('3'), findsOneWidget);
      expect(find.text('n-w1'), findsOneWidget);
      expect(find.text('n-r1'), findsOneWidget);
      expect(find.text('n-r2'), findsOneWidget);
      // sin movimiento en 6 h, sin movimiento desde que arrancó la PC, o cerrada: quedan solo en Código
      expect(find.text('n-v1'), findsNothing);
      expect(find.text('n-n1'), findsNothing);
      expect(find.text('n-m1'), findsNothing);
      expect(find.textContaining('hace 25 min'), findsOneWidget);
      expect(find.textContaining('hace 3 h'), findsOneWidget);
      // la más reciente primero
      expect(
        t.getTopLeft(find.text('n-r1')).dy,
        lessThan(t.getTopLeft(find.text('n-r2')).dy),
      );
    },
  );

  testWidgets('una sesión que espera va en «Necesitan atención», no en curso', (
    t,
  ) async {
    await _abrir(
      t,
      sesiones: [
        _ses('a1', 'attention', hace: const Duration(minutes: 1)),
        _ses('r1', 'idle', hace: const Duration(minutes: 2)),
      ],
    );
    expect(find.text(T.necesitanAtencion), findsOneWidget);
    expect(find.text(T.enCurso), findsOneWidget);
    expect(
      t.getTopLeft(find.text('n-a1')).dy,
      lessThan(t.getTopLeft(find.text('n-r1')).dy),
    );
  });

  testWidgets('tocar ✓ permite y la fila desaparece', (t) async {
    final api = _Api();
    final c = await _abrir(
      t,
      sesiones: [_ses('s1', 'attention')],
      permisos: [
        _perm('p1', 'Bash', {'command': 'ls'}),
      ],
      api: api,
    );
    await t.tap(find.byKey(const Key('permiso-permitir')));
    await t.pumpAndSettle();
    expect(api.enviados.single, 'POST /api/permissions/p1 {decision: allow}');
    expect(c.permisos, isEmpty);
  });

  testWidgets('tocar ✗ rechaza', (t) async {
    final api = _Api();
    await _abrir(
      t,
      sesiones: [_ses('s1', 'attention')],
      permisos: [
        _perm('p1', 'Bash', {'command': 'ls'}),
      ],
      api: api,
    );
    await t.tap(find.byKey(const Key('permiso-rechazar')));
    await t.pumpAndSettle();
    expect(api.enviados.single, 'POST /api/permissions/p1 {decision: deny}');
  });

  testWidgets('si falla el envío avisa y la fila sigue', (t) async {
    final api = _Api()..falla = true;
    await _abrir(
      t,
      sesiones: [_ses('s1', 'attention')],
      permisos: [
        _perm('p1', 'Bash', {'command': 'ls'}),
      ],
      api: api,
    );
    await t.tap(find.byKey(const Key('permiso-permitir')));
    await t.pumpAndSettle();
    expect(find.text(T.noSePudoDecidir), findsOneWidget);
    expect(find.text('ls'), findsOneWidget);
  });

  testWidgets('una pregunta no tiene ✓ ni ✗: se responde tocándola', (t) async {
    await _abrir(
      t,
      sesiones: [_ses('s1', 'attention')],
      permisos: [
        _perm('p1', 'AskUserQuestion', {
          'questions': [
            {'question': '¿Dónde filtramos?', 'options': []},
          ],
        }),
      ],
    );
    expect(find.byKey(const Key('permiso-permitir')), findsNothing);
    expect(find.text('¿Dónde filtramos?'), findsOneWidget);
    expect(find.text(T.responder), findsOneWidget);
  });

  testWidgets('una pregunta mal formada no rompe la pantalla', (t) async {
    await _abrir(
      t,
      sesiones: [_ses('s1', 'attention')],
      permisos: [
        _perm('p1', 'AskUserQuestion', {'questions': 'x'}),
      ],
    );
    expect(find.byKey(const Key('permiso-permitir')), findsNothing);
  });

  test(
    'resumen: comando, ruta, primer texto o el nombre de la herramienta',
    () {
      expect(_perm('a', 'Bash', {'command': 'ls\nmás'}).resumen, 'ls');
      expect(
        _perm('a', 'Edit', {'file_path': '/x/y.dart', 'old': 'a'}).resumen,
        '/x/y.dart',
      );
      expect(_perm('a', 'Otra', {'n': 1, 'texto': 'hola'}).resumen, 'hola');
      expect(_perm('a', 'Vacia', {}).resumen, 'Vacia');
    },
  );

  Map<String, dynamic> orqJson(String id, {List<Map<String, dynamic>> workers = const [], int pending = 0}) => {
    'id': id,
    'name': 'orq-$id',
    'profile': 'work',
    'alive': true,
    'state': 'idle',
    'config': <String, dynamic>{},
    'workers': workers,
    'runs': <dynamic>[],
    'pending': pending,
    'active': workers.where((w) => w['status'] == 'running').length,
  };

  testWidgets('un orquestador que espera un permiso va en atención y abre su pantalla; uno que trabaja, en curso', (t) async {
    Orq? abierto;
    final c = Controlador(_Api())
      ..estado = Estado(boot: 'b', workspaces: [], sesiones: [])
      ..permisos = []
      ..conectada = true
      ..orquestadores = [
        Orq.desde(orqJson('a', pending: 1, workers: [
          {
            'id': 'w1',
            'name': 'back',
            'status': 'waiting',
            'pending': [
              {'id': 'p1', 'tool': 'Bash', 'summary': 'ls'},
            ],
          },
        ])),
        Orq.desde(orqJson('b', workers: [
          {'id': 'w2', 'name': 'front', 'status': 'running'},
        ])),
      ];
    await t.pumpWidget(
      MaterialApp(
        theme: buildTheme(),
        home: Scaffold(body: Atencion(controlador: c, alAbrirOrq: (o) => abierto = o)),
      ),
    );
    expect(find.text(T.necesitanAtencion), findsOneWidget);
    expect(find.text(T.enCurso), findsOneWidget);
    expect(find.text('orq-a'), findsOneWidget);
    expect(find.text('orq-b'), findsOneWidget);
    expect(find.textContaining(T.sigueGestionTitulo), findsOneWidget);
    await t.tap(find.byKey(const Key('atencion-orq-a')));
    expect(abierto?.id, 'a');
  });
}
