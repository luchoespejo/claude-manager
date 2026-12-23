import 'package:claude_manager_v3/api.dart';
import 'package:claude_manager_v3/controlador.dart';
import 'package:claude_manager_v3/modelos.dart';
import 'package:claude_manager_v3/prs.dart';
import 'package:claude_manager_v3/screens/prs.dart';
import 'package:claude_manager_v3/screens/prs_repos.dart';
import 'package:claude_manager_v3/textos.dart';
import 'package:claude_manager_v3/theme.dart';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:shared_preferences/shared_preferences.dart';

Map<String, dynamic> _pr(
  int n, {
  bool toReview = false,
  bool mine = false,
  String mergeable = 'yes',
  String repo = 'acme/api',
}) => {
  'repo': repo,
  'owner': repo.split('/').first,
  'number': n,
  'title': 'Arreglo $n',
  'url': 'https://github.com/acme/api/pull/$n',
  'author': mine ? 'yo' : 'ana',
  'head': 'fix/$n',
  'base': 'main',
  'review': 'required',
  'checks': 'success',
  'mergeable': mergeable,
  'updated': '2026-12-09T10:00:00Z',
  'reviewers': [
    {'login': 'yo', 'state': 'pending'},
  ],
  'toReview': toReview,
  'mine': mine,
};

class _Api extends Api {
  final pedidos = <String>[];
  final enviados = <String>[];

  @override
  Future<dynamic> obtener(String ruta) async {
    pedidos.add(ruta);
    if (ruta.startsWith('/api/m/prs/')) {
      return {
        'pr': {'body': 'Descripción del PR'},
        'diff': '+ línea',
      };
    }
    if (ruta.startsWith('/api/m/prs')) {
      return {
        'viewer': 'yo',
        'owners': ['acme'],
        'prs': [
          _pr(12, toReview: true),
          _pr(13, mine: true),
          _pr(14, mergeable: 'conflicts'),
          _pr(15, repo: 'acme/web'),
        ],
        'reviewers': [
          {'name': 'Senior', 'skill': '/review-pr', 'profile': 'Work'},
        ],
        'at': DateTime.now().millisecondsSinceEpoch,
      };
    }
    return [];
  }

  @override
  Future<dynamic> enviar(String metodo, String ruta, [Object? cuerpo]) async {
    enviados.add('$metodo $ruta $cuerpo');
    return {'ok': true};
  }
}

Controlador _con(Api api) => Controlador(api)
  ..estado = Estado(
    boot: 'b',
    workspaces: const [],
    sesiones: [
      Sesion(
        id: 's1',
        workspace: 'w',
        nombre: 'revisora',
        perfil: 'work',
        cwd: '',
        tipo: 'claude',
        viva: true,
        estado: 'idle',
        detalle: '',
        esOrquestador: false,
      ),
    ],
  )
  ..conectada = true;

Future<_Api> _montar(WidgetTester t) async {
  final api = _Api();
  await t.pumpWidget(
    MaterialApp(
      theme: buildTheme(),
      home: Scaffold(
        body: PanelPrs(api: api, controlador: _con(api)),
      ),
    ),
  );
  await t.pumpAndSettle();
  return api;
}

/// Los PRs arrancan dentro de su repo cerrado: abrirlo para verlos.
Future<void> _expandir(WidgetTester t, [String repo = 'acme/api']) async {
  await t.tap(find.byKey(Key('prs-repo-$repo')));
  await t.pumpAndSettle();
}

void main() {
  testWidgets(
    'los cuatro filtros entran en una pantalla angosta con fuente grande',
    (t) async {
      t.view.physicalSize = const Size(360 * 3, 800 * 3);
      t.view.devicePixelRatio = 3;
      t.platformDispatcher.textScaleFactorTestValue = 1.3;
      addTearDown(t.view.reset);
      addTearDown(t.platformDispatcher.clearTextScaleFactorTestValue);
      await _montar(t);
      expect(t.takeException(), isNull);
      for (final f in FiltroPr.values) {
        final r = t.getRect(find.byKey(Key('prs-filtro-${f.name}')));
        expect(r.right, lessThanOrEqualTo(360));
      }
    },
  );

  setUp(() {
    SharedPreferences.setMockInitialValues({});
    ReposPr.ocultos.value = {};
  });

  test('chequeoMerge: borrador y conflictos bloquean; checks y aprobación solo avisan', () {
    expect(
      chequeoMerge(Pr.desde({..._pr(1), 'draft': true})).bloqueo,
      isNotNull,
    );
    expect(
      chequeoMerge(Pr.desde(_pr(1, mergeable: 'conflicts'))).bloqueo,
      isNotNull,
    );
    final c = chequeoMerge(Pr.desde({..._pr(1), 'checks': 'failure'}));
    expect(c.bloqueo, isNull);
    expect(c.avisos, hasLength(2)); // checks que fallan y sin aprobación
  });

  testWidgets('la bandeja arranca en «Revisar» y cada pestaña cuenta lo suyo', (
    t,
  ) async {
    final api = await _montar(t);
    expect(api.pedidos, ['/api/m/prs']);
    // Arranca cerrado: se ve el repo con su cantidad, no los PRs.
    expect(find.text('Arreglo 12'), findsNothing);
    await _expandir(t);
    expect(find.text('Arreglo 12'), findsOneWidget);
    expect(find.text('Arreglo 13'), findsNothing);
    await t.tap(find.byKey(const Key('prs-filtro-todos')));
    await t.pumpAndSettle();
    expect(find.text('Arreglo 13'), findsOneWidget);
    expect(find.text('Arreglo 14'), findsOneWidget);
    expect(find.text('Arreglo 15'), findsNothing);
    await _expandir(t, 'acme/web');
    expect(find.text('Arreglo 15'), findsOneWidget);
  });

  testWidgets(
    'la lista guardada de hace menos de 15 minutos se usa sin consultar',
    (t) async {
      await _montar(t);
      final api = await _montar(t);
      expect(api.pedidos, isEmpty);
    },
  );

  testWidgets('aprobar pide confirmación y publica en la ruta del celular', (
    t,
  ) async {
    final api = await _montar(t);
    await _expandir(t);
    await t.tap(find.text('Arreglo 12'));
    await t.pumpAndSettle();
    expect(find.text('Descripción del PR'), findsOneWidget);
    await t.tap(find.byKey(const Key('pr-aprobar')));
    await t.pumpAndSettle();
    expect(find.text(T.prsAprobarTitulo), findsOneWidget);
    expect(api.enviados, isEmpty);
    await t.tap(find.byKey(const Key('pr-publicar')));
    await t.pumpAndSettle();
    expect(
      api.enviados.single,
      startsWith('POST /api/m/prs/acme/api/12/review {event: approve'),
    );
  });

  testWidgets('en un PR propio no ofrece aprobar', (t) async {
    final api = await _montar(t);
    await t.tap(find.byKey(const Key('prs-filtro-mios')));
    await t.pumpAndSettle();
    await _expandir(t);
    await t.tap(find.text('Arreglo 13'));
    await t.pumpAndSettle();
    await t.tap(find.byKey(const Key('pr-aprobar')));
    await t.pumpAndSettle();
    expect(find.text(T.prsTuyo), findsOneWidget);
    expect(api.enviados, isEmpty);
  });

  testWidgets('mergear con conflictos no deja confirmar', (t) async {
    final api = await _montar(t);
    await t.tap(find.byKey(const Key('prs-filtro-todos')));
    await t.pumpAndSettle();
    await _expandir(t);
    await t.tap(find.text('Arreglo 14'));
    await t.pumpAndSettle();
    await t.tap(find.byKey(const Key('pr-mas')));
    await t.pumpAndSettle();
    await t.tap(find.text(T.prsMergear).last);
    await t.pumpAndSettle();
    expect(find.byKey(const Key('merge-bloqueo')), findsOneWidget);
    final b = t.widget<FilledButton>(find.byKey(const Key('merge-confirmar')));
    expect(b.onPressed, isNull);
    expect(api.enviados, isEmpty);
  });

  testWidgets(
    'mandar a una sesión abierta nombra solo el revisor y la sesión',
    (t) async {
      final api = await _montar(t);
      await _expandir(t);
      await t.tap(find.text('Arreglo 12'));
      await t.pumpAndSettle();
      await t.tap(find.byKey(const Key('pr-revisar')));
      await t.pumpAndSettle();
      await t.tap(find.byKey(const Key('revisor-Senior')));
      await t.pumpAndSettle();
      await t.tap(find.byKey(const Key('revisar-en-s1')));
      await t.pumpAndSettle();
      await t.tap(find.byKey(const Key('confirmar-accion')));
      await t.pumpAndSettle();
      expect(
        api.enviados.single,
        'POST /api/m/prs/acme/api/12/send {reviewer: Senior, session: s1}',
      );
    },
  );

  testWidgets('un repo oculto en el celular no se ve ni se cuenta', (t) async {
    await _montar(t);
    await t.tap(find.byKey(const Key('prs-filtro-todos')));
    await t.pumpAndSettle();
    expect(find.byKey(const Key('prs-repo-acme/web')), findsOneWidget);
    expect(find.text('Todos 4'), findsOneWidget);
    await ReposPr.guardar({'acme/web'});
    await t.pumpAndSettle();
    expect(find.byKey(const Key('prs-repo-acme/web')), findsNothing);
    expect(find.text('Todos 3'), findsOneWidget);
    final p = await SharedPreferences.getInstance();
    expect(p.getStringList('prs_repos_ocultos'), ['acme/web']);
  });

  testWidgets(
    'elegir repos lista los de la bandeja guardada y oculta al destildar',
    (t) async {
      await _montar(t);
      await t.pumpWidget(
        MaterialApp(theme: buildTheme(), home: const ElegirReposPr()),
      );
      await t.pumpAndSettle();
      expect(find.byKey(const Key('prs-repos-acme/api')), findsOneWidget);
      await t.tap(find.byKey(const Key('prs-repos-acme/web')));
      await t.pumpAndSettle();
      expect(ReposPr.ocultos.value, {'acme/web'});
      await t.tap(find.byKey(const Key('prs-repos-todos')));
      await t.pumpAndSettle();
      expect(ReposPr.ocultos.value, isEmpty);
    },
  );
}
