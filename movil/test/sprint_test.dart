import 'package:claude_manager_v3/api.dart';
import 'package:claude_manager_v3/controlador.dart';
import 'package:claude_manager_v3/modelos.dart';
import 'package:claude_manager_v3/screens/tarjetas.dart';
import 'package:claude_manager_v3/sprint_jira.dart';
import 'package:claude_manager_v3/textos.dart';
import 'package:claude_manager_v3/theme.dart';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:shared_preferences/shared_preferences.dart';

const _dia = Duration.millisecondsPerDay;
final _inicio = DateTime(2026, 10, 13).millisecondsSinceEpoch;
final _fin = DateTime(2026, 10, 27).millisecondsSinceEpoch;
final _ahora = DateTime(2026, 10, 23, 12).millisecondsSinceEpoch;

Map<String, dynamic> _json({int? ahora, int? fin}) {
  final cerradas = [0, 0, 2, 1, 1, 0, 2, 3, 4, 2, 2];
  var rest = 40;
  return {
    'account': 'a1',
    'sprint': {
      'id': 7,
      'name': 'Sprint 14',
      'start': _inicio,
      'end': fin ?? _fin,
      'goal': 'Cerrar el piloto',
    },
    'now': ahora ?? _ahora,
    'subtasks': true,
    'total': 40,
    'counts': {'todo': 11, 'doing': 12, 'done': 17, 'cancelled': 2},
    'points': {'total': 34.0, 'done': 13.0, 'rated': 22},
    'unassigned': 4,
    'closedWeek': 9,
    'closedBefore': 6,
    'days': [
      for (var i = 0; i < cerradas.length; i++)
        {
          'day': _inicio + i * _dia,
          'closed': cerradas[i],
          'remaining': rest -= cerradas[i],
        },
    ],
    'byPerson': [
      {'name': 'ana', 'todo': 2, 'doing': 3, 'done': 6},
      {'name': 'Sin asignar', 'todo': 4, 'doing': 0, 'done': 0},
    ],
    'byModule': [
      {'name': 'CLI', 'todo': 3, 'doing': 4, 'done': 5},
      {'name': 'otros', 'todo': 1, 'doing': 1, 'done': 2},
    ],
    'watch': [
      {
        'key': 'PROY-471',
        'summary': 'El control anti-inventos no protege',
        'status': 'En curso',
        'reason': 'stalled',
        'days': 6,
      },
      {
        'key': 'PROY-544',
        'summary': 'Reglas contradictorias',
        'status': 'Por hacer',
        'reason': 'unassigned',
      },
    ],
  };
}

class _Api extends Api {
  final pedidos = <String>[];
  List<dynamic> sprints = [_json()];

  @override
  Future<dynamic> obtener(String ruta) async {
    pedidos.add(ruta);
    if (ruta.startsWith('/api/m/jira/sprints')) return sprints;
    if (ruta == '/api/m/jira/cards') {
      return [
        {
          'account': 'a1',
          'name': 'Acme',
          'color': '#7aa2f7',
          'fetchedAt': 1,
          'issues': [
            {
              'key': 'PROY-707',
              'summary': 'Mensaje claro',
              'status': 'Por hacer',
              'category': 'todo',
              'priority': 'Alta',
              'url': 'https://x.atlassian.net/browse/PROY-707',
            },
          ],
        },
      ];
    }
    if (ruta == '/api/m/jira/events') return {'events': []};
    if (ruta == '/api/permissions') return [];
    return {'sessions': []};
  }

  @override
  Future<dynamic> enviar(String metodo, String ruta, [Object? cuerpo]) async =>
      null;
}

void main() {
  avisos();
  setUp(() => SharedPreferences.setMockInitialValues({}));

  group('SprintVista', () {
    test('lee lo que manda la PC y calcula tiempo, ritmo y proyección', () {
      final v = SprintVista.desde(_json());
      expect((v.total, v.hechas, v.enCurso, v.porHacer), (40, 17, 12, 11));
      expect(v.canceladas, 2);
      expect(v.duracion, 14);
      expect(v.transcurridos, 10);
      expect(v.quedan, 4);
      expect(v.vencidoHace, 0);
      expect(v.pctTiempo, 75);
      expect(v.pctTrabajo, 43);
      expect(v.restantes, 23);
      expect(v.ritmo, closeTo(1.7, 0.01));
      expect(v.ritmoNecesario, closeTo(5.75, 0.01));
      expect(v.proyectadas, 16); // 23 - 1,7 × 4
      expect(v.atrasado, isTrue);
      expect(v.mensaje, contains('por detrás'));
      expect(v.mirar.first.quieta, isTrue);
      expect(v.mirar.last.quieta, isFalse);
    });

    test('un sprint vencido no proyecta ni pide ritmo', () {
      final v = SprintVista.desde(
        _json(ahora: DateTime(2026, 11, 9, 12).millisecondsSinceEpoch),
      );
      expect(v.vencidoHace, 14); // 13,5 días, se redondea hacia arriba
      expect(v.quedan, 0);
      expect(v.ritmoNecesario, isNull);
      expect(v.proyectadas, v.restantes);
      expect(v.mensaje, contains('venció'));
    });

    test('un sprint sin fechas no rompe nada', () {
      final j = _json();
      (j['sprint'] as Map)
        ..['start'] = 0
        ..['end'] = 0;
      final v = SprintVista.desde(j);
      expect(v.tieneFechas, isFalse);
      expect((v.duracion, v.pctTiempo, v.vencidoHace), (0, 0, 0));
    });
  });

  Future<_Api> abrir(WidgetTester t, {List<dynamic>? sprints}) async {
    t.view
      ..physicalSize = const Size(800, 2400)
      ..devicePixelRatio = 1;
    addTearDown(t.view.reset);
    final api = _Api();
    if (sprints != null) api.sprints = sprints;
    final c = Controlador(api)
      ..estado = Estado(boot: 'b', workspaces: const [], sesiones: const [])
      ..conectada = true;
    await c.refrescar();
    await t.pumpWidget(
      MaterialApp(
        theme: buildTheme(),
        home: Scaffold(
          body: Tarjetas(controlador: c, api: api),
        ),
      ),
    );
    await t.tap(find.text(T.tarjetasSprint));
    await t.pumpAndSettle();
    return api;
  }

  testWidgets('Sprint muestra el panorama y pide el sprint a la PC', (t) async {
    final api = await abrir(t);
    expect(api.pedidos, contains('/api/m/jira/sprints?account=a1&subtasks=0'));
    expect(find.text('Sprint 14'), findsOneWidget);
    expect(find.text('Quedan 4 días'), findsOneWidget);
    expect(find.text(T.sprintTiempoTrabajo.toUpperCase()), findsOneWidget);
    expect(find.textContaining('Va por detrás del tiempo'), findsOneWidget);
    expect(find.text('PROY-471'), findsOneWidget);
    expect(find.text('En curso hace 6 días'), findsOneWidget);
  });

  testWidgets('arrastrar hacia abajo en el sprint vuelve a pedirlo a la PC', (
    t,
  ) async {
    final api = await abrir(t);
    final pedido = '/api/m/jira/sprints?account=a1&subtasks=0';
    final antes = api.pedidos.where((r) => r == pedido).length;
    await t.fling(find.byType(ListView), const Offset(0, 1200), 1000);
    await t.pumpAndSettle();
    expect(api.pedidos.where((r) => r == pedido).length, antes + 1);
  });

  testWidgets('arrastrar hacia abajo en la lista de foco refresca Jira', (
    t,
  ) async {
    final api = await abrir(t);
    await t.tap(find.text(T.tarjetasFoco));
    await t.pumpAndSettle();
    final antes = api.pedidos.where((r) => r == '/api/m/jira/cards').length;
    await t.fling(find.byType(ListView), const Offset(0, 1200), 1000);
    await t.pumpAndSettle();
    expect(
      api.pedidos.where((r) => r == '/api/m/jira/cards').length,
      antes + 1,
    );
  });

  testWidgets('el selector cambia entre panorama, ritmo y equipo', (t) async {
    await abrir(t);
    await t.tap(find.text(T.sprintRitmo));
    await t.pumpAndSettle();
    expect(find.byKey(const Key('sprint-burndown')), findsOneWidget);
    expect(find.byKey(const Key('sprint-barras')), findsOneWidget);
    expect(find.textContaining('~16', findRichText: true), findsOneWidget);
    await t.tap(find.text(T.sprintEquipo));
    await t.pumpAndSettle();
    expect(find.text(T.sprintPorPersona.toUpperCase()), findsOneWidget);
    expect(find.text('Sin asignar'), findsOneWidget);
    expect(find.text('CLI'), findsOneWidget);
    // La elección se recuerda para la próxima vez.
    final p = await SharedPreferences.getInstance();
    expect(p.getString('ui_sprint_modo'), 'eq');
  });

  testWidgets(
    'las subtareas arrancan sin contarse; contarlas vuelve a pedir el sprint',
    (t) async {
      final api = await abrir(t);
      await t.tap(find.byKey(const Key('sprint-subtareas')));
      await t.pumpAndSettle();
      expect(
        api.pedidos,
        contains('/api/m/jira/sprints?account=a1&subtasks=1'),
      );
    },
  );

  testWidgets('sin sprint activo lo dice', (t) async {
    await abrir(t, sprints: const []);
    expect(find.text(T.sprintSinActivoTitulo), findsOneWidget);
    expect(find.text(T.sprintSinActivo), findsOneWidget);
  });
}

void avisos() {
  test('una mención de Jira se lee como mención, no como asignación', () {
    final a = AvisoJira.desde({
      'id': '1',
      'kind': 'mention',
      'key': 'PROY-5',
      'from': 'Ana',
      'to': '@Ana ¿podés mirar?',
    });
    expect(a.texto, 'Ana te mencionó en PROY-5');
  });
}
