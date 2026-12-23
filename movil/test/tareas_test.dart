import 'package:claude_manager_v3/api.dart';
import 'package:claude_manager_v3/controlador.dart';
import 'package:claude_manager_v3/screens/tareas.dart';
import 'package:claude_manager_v3/textos.dart';
import 'package:claude_manager_v3/theme.dart';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:shared_preferences/shared_preferences.dart';

/// PC falsa: lleva su lista de tareas y la cambia cuando la app le manda algo, como el servidor.
class _ApiPc extends Api {
  _ApiPc() {
    base = 'http://x';
    cookie = 'c=1';
  }

  final enviados = <String>[];
  bool falla = false;
  var tareas = <Map<String, dynamic>>[
    {'id': 't1', 'workspace': 'a', 'text': 'revisar #deploy', 'done': false},
    {'id': 't2', 'workspace': 'a', 'text': 'ya hecha', 'done': true},
    {'id': 't3', 'workspace': 'b', 'text': 'de otro workspace', 'done': false},
  ];

  @override
  Future<dynamic> obtener(String ruta) async {
    if (ruta == '/api/permissions') return [];
    return {
      'boot': 'b',
      'workspaces': [
        {'id': 'a', 'name': 'Acme'},
        {'id': 'b', 'name': 'Initech'},
      ],
      'sessions': <Map<String, dynamic>>[],
      'tasks': tareas,
    };
  }

  @override
  Future<dynamic> enviar(String metodo, String ruta, [Object? cuerpo]) async {
    enviados.add('$metodo $ruta${cuerpo == null ? '' : ' $cuerpo'}');
    if (falla) throw ApiError(500, 'roto');
    final c = cuerpo as Map<String, dynamic>?;
    if (metodo == 'POST') {
      tareas.add({
        'id': 'n${tareas.length}',
        'workspace': c!['workspace'],
        'text': c['text'],
        'done': false,
      });
    } else if (metodo == 'PATCH') {
      final t = tareas.firstWhere((x) => ruta.endsWith(x['id'] as String));
      if (c!.containsKey('done')) t['done'] = c['done'];
      if (c.containsKey('text')) t['text'] = c['text'];
    } else if (metodo == 'DELETE') {
      tareas.removeWhere((x) => ruta.endsWith(x['id'] as String));
    }
    return null;
  }
}

void main() {
  late _ApiPc api;
  late Controlador c;

  setUp(() async {
    SharedPreferences.setMockInitialValues({});
    api = _ApiPc();
    c = Controlador(api);
    await c.refrescar();
  });

  Future<void> abrir(WidgetTester t) async {
    t.view
      ..physicalSize = const Size(800, 1600)
      ..devicePixelRatio = 1;
    addTearDown(t.view.reset);
    await t.pumpWidget(
      MaterialApp(
        theme: buildTheme(),
        home: Scaffold(
          body: PestanaTareas(controlador: c, workspaceId: 'a'),
        ),
      ),
    );
    await t.pump();
  }

  test('el estado trae las tareas', () {
    expect(c.estado!.tareas.length, 3);
    expect(c.estado!.tareas.first.texto, 'revisar #deploy');
  });

  testWidgets('muestra solo las pendientes del workspace de la sesión', (
    t,
  ) async {
    await abrir(t);
    expect(find.text('revisar #deploy', findRichText: true), findsOneWidget);
    expect(find.text('ya hecha', findRichText: true), findsNothing);
    expect(find.text('de otro workspace', findRichText: true), findsNothing);
    expect(find.text('1 pendiente'), findsOneWidget);
  });

  testWidgets('el filtro Hechas y Todas', (t) async {
    await abrir(t);
    await t.tap(find.text(T.tareasHechas));
    await t.pump();
    expect(find.text('ya hecha', findRichText: true), findsOneWidget);
    expect(find.text('revisar #deploy', findRichText: true), findsNothing);
    await t.tap(find.text(T.tareasTodas));
    await t.pump();
    expect(find.text('ya hecha', findRichText: true), findsOneWidget);
    expect(find.text('revisar #deploy', findRichText: true), findsOneWidget);
  });

  testWidgets('agregar manda el workspace y el texto, y limpia la caja', (
    t,
  ) async {
    await abrir(t);
    await t.enterText(find.byKey(const Key('tarea-nueva')), 'comprar pan');
    await t.tap(find.byKey(const Key('tarea-agregar')));
    await t.runAsync(
      () => Future<void>.delayed(const Duration(milliseconds: 50)),
    );
    await t.pump();
    expect(
      api.enviados.single,
      "POST /api/tasks {workspace: a, text: comprar pan}",
    );
    expect(find.text('comprar pan', findRichText: true), findsOneWidget);
    expect(
      t
          .widget<TextField>(find.byKey(const Key('tarea-nueva')))
          .controller!
          .text,
      '',
    );
  });

  testWidgets('tildar manda done:true y la tarea sale de Pendientes', (
    t,
  ) async {
    await abrir(t);
    await t.tap(find.byType(Checkbox).first);
    await t.runAsync(
      () => Future<void>.delayed(const Duration(milliseconds: 50)),
    );
    await t.pump();
    expect(api.enviados.single, 'PATCH /api/tasks/t1 {done: true}');
    expect(find.text('revisar #deploy', findRichText: true), findsNothing);
  });

  testWidgets('tocar el texto edita', (t) async {
    await abrir(t);
    await t.tap(find.text('revisar #deploy', findRichText: true));
    await t.pumpAndSettle();
    await t.enterText(
      find.byKey(const Key('tarea-editar')),
      'revisar el deploy',
    );
    await t.tap(find.text(T.guardar));
    await t.runAsync(
      () => Future<void>.delayed(const Duration(milliseconds: 50)),
    );
    await t.pumpAndSettle();
    expect(
      api.enviados.single,
      'PATCH /api/tasks/t1 {text: revisar el deploy}',
    );
    expect(find.text('revisar el deploy', findRichText: true), findsOneWidget);
  });

  testWidgets('borrar manda DELETE y la quita', (t) async {
    await abrir(t);
    await t.tap(find.byTooltip(T.tareaBorrar).first);
    await t.runAsync(
      () => Future<void>.delayed(const Duration(milliseconds: 50)),
    );
    await t.pump();
    expect(api.enviados.single, 'DELETE /api/tasks/t1');
    expect(find.text(T.tareasVacias), findsNothing);
    expect(find.text('revisar #deploy', findRichText: true), findsNothing);
  });

  testWidgets('si falla avisa y no pierde lo escrito', (t) async {
    api.falla = true;
    await abrir(t);
    await t.enterText(find.byKey(const Key('tarea-nueva')), 'no se manda');
    await t.tap(find.byKey(const Key('tarea-agregar')));
    await t.runAsync(
      () => Future<void>.delayed(const Duration(milliseconds: 50)),
    );
    await t.pump();
    expect(find.text(T.tareaNoSePudo), findsOneWidget);
    expect(find.text('no se manda'), findsOneWidget);
  });

  testWidgets('borrar ofrece deshacer y deshacer vuelve a crear la tarea', (t) async {
    await abrir(t);
    await t.tap(find.byTooltip(T.tareaBorrar).first);
    await t.runAsync(
      () => Future<void>.delayed(const Duration(milliseconds: 50)),
    );
    await t.pump();
    await t.pump(const Duration(milliseconds: 500));
    expect(find.text(T.tareaBorrada), findsOneWidget);
    await t.tap(find.text(T.deshacer));
    await t.runAsync(
      () => Future<void>.delayed(const Duration(milliseconds: 50)),
    );
    await t.pump();
    expect(api.enviados.last, contains('POST /api/tasks'));
    expect(api.enviados.last, contains('text: revisar #deploy'));
    expect(find.text('revisar #deploy', findRichText: true), findsOneWidget);
  });
}
