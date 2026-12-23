import 'package:claude_manager_v3/api.dart';
import 'package:claude_manager_v3/controlador.dart';
import 'package:claude_manager_v3/modelos.dart';
import 'package:claude_manager_v3/screens/codigo.dart';
import 'package:claude_manager_v3/textos.dart';
import 'package:claude_manager_v3/theme.dart';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';

Sesion _ses(
  String id,
  String ws, {
  String estado = 'idle',
  bool viva = true,
  String detalle = '',
  bool orq = false,
  String tipo = 'claude',
  String perfil = 'work',
}) => Sesion(
  id: id,
  workspace: ws,
  nombre: 'n-$id',
  perfil: perfil,
  cwd: '',
  tipo: tipo,
  viva: viva,
  estado: estado,
  detalle: detalle,
  esOrquestador: orq,
);

Permiso _perm(String sid) => Permiso(
  id: 'p-$sid',
  sesion: sid,
  herramienta: 'Bash',
  entrada: {'command': 'git status'},
  creado: 1,
);

Future<void> _abrir(
  WidgetTester t,
  List<Sesion> sesiones, {
  List<Permiso> permisos = const [],
  void Function(Sesion)? alAbrir,
}) async {
  final c = Controlador(Api())
    ..estado = Estado(
      boot: 'b',
      workspaces: [
        Workspace(id: 'a', nombre: 'Claude Manager', color: ''),
        Workspace(id: 'b', nombre: 'Acme', color: ''),
        Workspace(id: 'c', nombre: 'Vacío', color: ''),
      ],
      sesiones: sesiones,
    )
    ..permisos = permisos
    ..conectada = true;
  await t.pumpWidget(
    MaterialApp(
      theme: buildTheme(),
      home: Scaffold(
        body: Codigo(controlador: c, alAbrir: alAbrir),
      ),
    ),
  );
}

void main() {
  group('textoEstado', () {
    test('un permiso abierto manda sobre el estado', () {
      expect(
        textoEstado(_ses('1', 'a', estado: 'working'), _perm('1')),
        '${T.pidePermiso}: git status',
      );
    });
    test('detenida, espera, trabajando con y sin detalle', () {
      expect(
        textoEstado(_ses('1', 'a', viva: false, estado: 'working'), null),
        T.detenida,
      );
      expect(
        textoEstado(_ses('1', 'a', estado: 'attention'), null),
        T.esperaRespuesta,
      );
      expect(
        textoEstado(
          _ses('1', 'a', estado: 'working', detalle: 'leyendo m.css…'),
          null,
        ),
        'Trabajando · leyendo m.css…',
      );
      expect(
        textoEstado(_ses('1', 'a', estado: 'working'), null),
        T.trabajando,
      );
    });
  });

  testWidgets(
    'agrupa por workspace, con tira de filtros solo de los que tienen sesiones',
    (t) async {
      await _abrir(t, [_ses('1', 'a'), _ses('2', 'b'), _ses('3', 'b')]);
      expect(find.text('${T.todos} 3'), findsOneWidget);
      expect(find.text('Claude Manager 1'), findsOneWidget);
      expect(find.text('Acme 2'), findsOneWidget);
      expect(find.textContaining('Vacío'), findsNothing);
      expect(find.text('n-1'), findsOneWidget);
      expect(find.text('n-3'), findsOneWidget);
    },
  );

  testWidgets('deja afuera orquestadores y terminales', (t) async {
    await _abrir(t, [
      _ses('1', 'a'),
      _ses('2', 'a', orq: true),
      _ses('3', 'a', tipo: 'shell'),
    ]);
    expect(find.text('n-1'), findsOneWidget);
    expect(find.text('n-2'), findsNothing);
    expect(find.text('n-3'), findsNothing);
  });

  testWidgets('tocar un workspace filtra y «Todos» vuelve a mostrar todo', (
    t,
  ) async {
    await _abrir(t, [_ses('1', 'a'), _ses('2', 'b')]);
    await t.tap(find.text('Acme 1'));
    await t.pump();
    expect(find.text('n-1'), findsNothing);
    expect(find.text('n-2'), findsOneWidget);
    await t.tap(find.text('${T.todos} 2'));
    await t.pump();
    expect(find.text('n-1'), findsOneWidget);
  });

  testWidgets(
    'el grupo cuenta cuántas piden permiso y la fila muestra el comando',
    (t) async {
      await _abrir(
        t,
        [
          _ses('1', 'b', estado: 'attention'),
          _ses('2', 'b', estado: 'attention'),
          _ses('3', 'b'),
        ],
        permisos: [_perm('1'), _perm('2')],
      );
      expect(find.text(T.pidenPermiso(2)), findsOneWidget);
      expect(find.text('${T.pidePermiso}: git status'), findsNWidgets(2));
    },
  );

  testWidgets('tocar una sesión avisa cuál', (t) async {
    Sesion? abierta;
    await _abrir(t, [_ses('1', 'a')], alAbrir: (s) => abierta = s);
    await t.tap(find.text('n-1'));
    expect(abierta?.id, '1');
  });

  testWidgets('sin sesiones de código muestra el vacío', (t) async {
    await _abrir(t, [_ses('2', 'a', orq: true)]);
    expect(find.text(T.sinSesiones), findsOneWidget);
  });
}
