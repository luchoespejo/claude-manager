import 'package:claude_manager_v3/api.dart';
import 'package:claude_manager_v3/chat.dart';
import 'package:claude_manager_v3/controlador.dart';
import 'package:claude_manager_v3/modelos.dart';
import 'package:claude_manager_v3/screens/panel_uso.dart';
import 'package:claude_manager_v3/screens/sesion.dart';
import 'package:claude_manager_v3/textos.dart';
import 'package:claude_manager_v3/theme.dart';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';

class _Api extends Api {
  final pedidos = <String>[];
  bool falla = false;

  @override
  Future<dynamic> obtener(String ruta) async {
    pedidos.add(ruta);
    if (ruta.startsWith('/api/m/commands')) {
      if (falla) throw ApiError(500, 'roto');
      return [
        {
          'name': 'clear',
          'desc': 'Empezar una conversación nueva',
          'kind': 'claude',
        },
        {
          'name': 'compact',
          'desc': 'Resumir la conversación',
          'kind': 'claude',
        },
        {
          'name': 'git-commit-message',
          'desc': 'Genera mensajes de commit',
          'kind': 'skill · cuenta',
        },
        {
          'name': 'review-pr',
          'desc': 'Revisa un PR',
          'hint': '<número>',
          'kind': 'comando · proyecto',
        },
      ];
    }
    return {'sessions': []};
  }
}

class _Chat extends Chat {
  _Chat(super.api, super.id) {
    cargado = true;
    conectado = true;
  }

  @override
  Future<void> iniciar() async {}
}

final _sesion = Sesion(
  id: 's1',
  workspace: 'w',
  nombre: 'tester',
  perfil: 'work',
  cwd: '/x',
  tipo: 'claude',
  viva: true,
  estado: 'idle',
  detalle: '',
  esOrquestador: false,
);

void main() {
  group('filtrarComandos', () {
    const todos = [
      Comando(nombre: 'review-pr', descripcion: 'Revisa un PR'),
      Comando(nombre: 'clear', descripcion: 'Empezar de nuevo'),
      Comando(nombre: 'pr-docs', descripcion: 'Documenta un review'),
      Comando(nombre: 'compact', descripcion: 'Resumir y limpiar'),
    ];

    test('sin consulta salen todos en el orden original', () {
      expect(filtrarComandos(todos, '').map((c) => c.nombre), [
        'review-pr',
        'clear',
        'pr-docs',
        'compact',
      ]);
      expect(filtrarComandos(todos, '/').length, 4);
    });

    test('primero los que empiezan igual, luego los que lo contienen, al final la descripción', () {
      expect(filtrarComandos(todos, 'pr').map((c) => c.nombre), [
        'pr-docs',
        'review-pr',
      ]);
      expect(filtrarComandos(todos, '/cl').map((c) => c.nombre), ['clear']);
      // «limpiar» solo está en la descripción de compact
      expect(filtrarComandos(todos, 'limpiar').map((c) => c.nombre), [
        'compact',
      ]);
    });

    test('no distingue mayúsculas y puede no haber nada', () {
      expect(filtrarComandos(todos, 'CLEAR').length, 1);
      expect(filtrarComandos(todos, 'zzz'), isEmpty);
    });
  });

  group('buscador con «/» en el chat', () {
    late _Api api;
    late Controlador c;

    Future<void> abrir(WidgetTester t) async {
      api = _Api();
      c = Controlador(api)
        ..estado = Estado(boot: 'b', workspaces: [], sesiones: [_sesion]);
      await t.pumpWidget(
        MaterialApp(
          theme: buildTheme(),
          home: Scaffold(
            body: VistaChat(
              chat: _Chat(api, 's1'),
              controlador: c,
              sesionId: 's1',
              api: api,
            ),
          ),
        ),
      );
      await t.pump();
    }

    testWidgets('escribir «/» muestra la lista y no la pide antes', (t) async {
      await abrir(t);
      expect(find.byKey(const ValueKey('comando-clear')), findsNothing);
      expect(
        api.pedidos.where((r) => r.startsWith('/api/m/commands')),
        isEmpty,
      );

      await t.enterText(find.byType(TextField), '/');
      await t.pumpAndSettle();
      expect(find.byKey(const ValueKey('comando-clear')), findsOneWidget);
      expect(find.byKey(const ValueKey('comando-review-pr')), findsOneWidget);
      expect(find.text('<número>'), findsOneWidget);
      expect(api.pedidos, contains('/api/m/commands?sid=s1'));
    });

    testWidgets('lo que se escribe filtra y un espacio la cierra', (t) async {
      await abrir(t);
      await t.enterText(find.byType(TextField), '/com');
      await t.pumpAndSettle();
      expect(find.byKey(const ValueKey('comando-compact')), findsOneWidget);
      expect(find.byKey(const ValueKey('comando-clear')), findsNothing);

      await t.enterText(find.byType(TextField), '/compact ');
      await t.pumpAndSettle();
      expect(find.byKey(const ValueKey('comando-compact')), findsNothing);
    });

    testWidgets('texto que no empieza con «/» no abre nada ni pide nada', (
      t,
    ) async {
      await abrir(t);
      await t.enterText(find.byType(TextField), 'hola /clear');
      await t.pumpAndSettle();
      expect(find.byKey(const ValueKey('comando-clear')), findsNothing);
      expect(
        api.pedidos.where((r) => r.startsWith('/api/m/commands')),
        isEmpty,
      );
    });

    testWidgets('tocar una fila deja «/nombre » escrito y cierra la lista', (
      t,
    ) async {
      await abrir(t);
      await t.enterText(find.byType(TextField), '/git');
      await t.pumpAndSettle();
      await t.tap(find.byKey(const ValueKey('comando-git-commit-message')));
      await t.pumpAndSettle();
      expect(
        t.widget<TextField>(find.byType(TextField)).controller!.text,
        '/git-commit-message ',
      );
      expect(
        find.byKey(const ValueKey('comando-git-commit-message')),
        findsNothing,
      );
    });

    testWidgets('si no hay coincidencias lo dice', (t) async {
      await abrir(t);
      await t.enterText(find.byType(TextField), '/zzz');
      await t.pumpAndSettle();
      expect(find.text(T.comandosNada('zzz')), findsOneWidget);
    });

    testWidgets('si la PC falla avisa y reintenta al volver a escribir «/»', (
      t,
    ) async {
      await abrir(t);
      api.falla = true;
      await t.enterText(find.byType(TextField), '/');
      await t.pumpAndSettle();
      expect(find.text(T.comandosError), findsOneWidget);

      api.falla = false;
      await t.enterText(find.byType(TextField), '');
      await t.enterText(find.byType(TextField), '/');
      await t.pumpAndSettle();
      expect(find.byKey(const ValueKey('comando-clear')), findsOneWidget);
    });
  });

  group('teclado y panel de uso', () {
    testWidgets(
      'con el teclado abierto el panel de consumo se esconde y vuelve al cerrarlo',
      (t) async {
        final api = _Api();
        final c = Controlador(api)
          ..estado = Estado(boot: 'b', workspaces: [], sesiones: [_sesion]);
        t.view.devicePixelRatio = 1;
        t.view.physicalSize = const Size(400, 800);
        addTearDown(t.view.reset);
        await t.pumpWidget(
          MaterialApp(
            theme: buildTheme(),
            home: PantallaSesion(
              api: api,
              controlador: c,
              sesion: _sesion,
              chatDe: (_, _) => _Chat(api, 's1'),
            ),
          ),
        );
        await t.pump();
        await t.tap(find.text('tester'));
        await t.pump();
        expect(find.byType(PanelUso), findsOneWidget);

        t.view.viewInsets = const FakeViewPadding(bottom: 300);
        await t.pump();
        expect(find.byType(PanelUso), findsNothing);
        expect(find.byType(TextField), findsOneWidget);

        t.view.viewInsets = FakeViewPadding.zero;
        await t.pump();
        expect(find.byType(PanelUso), findsOneWidget);
      },
    );
  });
}
