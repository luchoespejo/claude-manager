import 'package:claude_manager_v3/api.dart';
import 'package:claude_manager_v3/chat.dart';
import 'package:claude_manager_v3/controlador.dart';
import 'package:claude_manager_v3/screens/sesion.dart';
import 'package:claude_manager_v3/textos.dart';
import 'package:claude_manager_v3/theme.dart';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:shared_preferences/shared_preferences.dart';

/// Api que lleva su propio «estado de la PC»: lo que se le manda lo anota y lo cambia, así el controlador real vuelve
/// a pedir y ve el resultado, igual que con el servidor.
class _ApiPc extends Api {
  _ApiPc() {
    base = 'http://x';
    cookie = 'c=1';
  }

  final enviados = <String>[];
  bool falla = false;
  Object? alBorrar; // lo que contesta la PC al cerrar (con ?worktree=remove manda un resumen)
  var estadoWt = <String, dynamic>{
    'exists': true,
    'branch': 'bugs-k7x2q',
    'dirty': 0,
    'unpushed': 0,
    'pending': false,
  };
  var sesiones = <Map<String, dynamic>>[
    {
      'id': 's1',
      'workspace': 'a',
      'name': 'app-demo',
      'profile': 'work',
      'cwd': '/x/p',
      'kind': 'claude',
      'alive': true,
      'state': 'idle',
    },
  ];

  @override
  Future<dynamic> obtener(String ruta) async {
    if (ruta == '/api/permissions') return [];
    if (ruta.endsWith('/worktree')) return estadoWt;
    return {
      'boot': 'b',
      'workspaces': [
        {'id': 'a', 'name': 'Acme'},
        {'id': 'b', 'name': 'Initech'},
      ],
      'sessions': sesiones,
    };
  }

  @override
  Future<dynamic> enviar(String metodo, String ruta, [Object? cuerpo]) async {
    enviados.add('$metodo $ruta${cuerpo == null ? '' : ' $cuerpo'}');
    if (falla) throw ApiError(500, 'roto');
    if (metodo == 'PATCH') {
      final s = sesiones.firstWhere((x) => ruta.endsWith(x['id'] as String));
      (cuerpo as Map).forEach((k, v) => s[k as String] = v);
    }
    if (metodo == 'DELETE') {
      sesiones = [
        for (final s in sesiones)
          if (!ruta.split('?').first.endsWith(s['id'] as String)) s,
      ];
      return alBorrar;
    }
    if (ruta.endsWith('/fork')) {
      final nueva = {
        'id': 's2',
        'workspace': 'a',
        'name': 'app-demo (rama)',
        'profile': 'work',
        'cwd': '/x/p',
        'kind': 'claude',
        'alive': true,
        'state': 'idle',
      };
      sesiones = [...sesiones, nueva];
      return nueva;
    }
    return null;
  }
}

class _ChatQuieto extends Chat {
  // Ya «cargado»: si no, la pantalla muestra un indicador que gira y pumpAndSettle nunca termina.
  _ChatQuieto(super.api, super.id) {
    cargado = true;
    conectado = true;
  }

  static final teclas = <String>[];

  @override
  Future<void> iniciar() async {}

  @override
  bool tecla(String k) {
    teclas.add(k);
    return true;
  }
}

void main() {
  late _ApiPc api;
  late Controlador c;

  setUp(() async {
    SharedPreferences.setMockInitialValues(
      {},
    ); // el controlador guarda el último estado
    api = _ApiPc();
    c = Controlador(api);
    await c.refrescar();
  });

  group('acciones del controlador', () {
    test('renombrar y mover mandan PATCH y se ven en el estado', () async {
      await c.renombrar('s1', 'nuevo');
      expect(api.enviados.last, 'PATCH /api/sessions/s1 {name: nuevo}');
      expect(c.sesionPorId('s1')!.nombre, 'nuevo');
      await c.moverA('s1', 'b');
      expect(c.sesionPorId('s1')!.workspace, 'b');
    });

    test('reiniciar manda restart; bifurcar devuelve el id de la nueva; cerrar saca la sesión', () async {
      await c.reiniciar('s1');
      expect(api.enviados.last, 'POST /api/sessions/s1/restart');
      expect(await c.bifurcar('s1'), 's2');
      expect(c.sesionPorId('s2')!.nombre, 'app-demo (rama)');
      await c.cerrar('s1');
      expect(api.enviados.last, 'DELETE /api/sessions/s1');
      expect(c.sesionPorId('s1'), isNull);
    });

    test('si el servidor falla, el error sube', () async {
      api.falla = true;
      await expectLater(c.reiniciar('s1'), throwsA(isA<ApiError>()));
    });

    test('cerrar borrando el worktree lo pide a la PC; con forzar lo confirma', () async {
      api.sesiones[0]['worktree'] = {'root': '/x/p', 'path': '/x/p-worktrees/bugs-k7x2q', 'branch': 'bugs-k7x2q'};
      await c.refrescar();
      expect(c.sesionPorId('s1')!.tieneWorktree, isTrue);
      expect(await c.cerrar('s1', borrarWorktree: true), isNull);
      expect(api.enviados.last, 'DELETE /api/sessions/s1?worktree=remove');
    });

    test('con forzar manda la confirmación', () async {
      await c.cerrar('s1', borrarWorktree: true, forzar: true);
      expect(api.enviados.last, 'DELETE /api/sessions/s1?worktree=remove&worktreeForce=1');
    });

    test('si la sesión se cerró pero el worktree quedó, devuelve el motivo', () async {
      api.alBorrar = {'worktree': 'kept', 'error': 'git se negó'};
      expect(await c.cerrar('s1', borrarWorktree: true), 'git se negó');
    });

    test('el estado dice si hay algo que se perdería', () async {
      api.estadoWt = {'exists': true, 'branch': 'b', 'dirty': 2, 'unpushed': 1, 'pending': true};
      final e = (await c.estadoWorktree('s1'))!;
      expect([e.sinCommitear, e.sinSubir, e.pendiente], [2, 1, true]);
    });
  });

  group('pantalla', () {
    Future<void> abrir(WidgetTester t) async {
      await t.pumpWidget(
        MaterialApp(
          theme: buildTheme(),
          home: Builder(
            builder: (context) => Scaffold(
              body: Center(
                child: TextButton(
                  onPressed: () => Navigator.of(context).push(
                    MaterialPageRoute<void>(
                      builder: (_) => PantallaSesion(
                        api: api,
                        controlador: c,
                        sesion: c.sesionPorId('s1')!,
                        chatDe: _ChatQuieto.new,
                      ),
                    ),
                  ),
                  child: const Text('abrir'),
                ),
              ),
            ),
          ),
        ),
      );
      await t.tap(find.text('abrir'));
      // Con la sesión «trabajando» el indicador de actividad anima sin parar y pumpAndSettle nunca terminaría.
      await t.pump();
      await t.pump(const Duration(seconds: 1));
    }

    testWidgets('el menú ⋮ ofrece las acciones y la ruta del repo', (t) async {
      await abrir(t);
      await t.tap(find.byTooltip(T.mas));
      await t.pumpAndSettle();
      for (final x in [
        T.menuRenombrar,
        T.menuReiniciar,
        T.menuBifurcar,
        T.menuMover,
        T.menuCopiarRepo,
        T.menuCerrar,
      ]) {
        expect(find.text(x), findsOneWidget);
      }
      // Muestra la carpeta de la sesión como detalle.
      expect(find.text('/x/p'), findsOneWidget);
      // Quieta: no hay nada que interrumpir.
      expect(find.text(T.menuInterrumpir), findsNothing);
      expect(find.text(T.menuCancelarCtrlC), findsNothing);
    });

    testWidgets('trabajando: el menú ofrece Interrumpir y Cancelar (Ctrl+C)', (
      t,
    ) async {
      _ChatQuieto.teclas.clear();
      api.sesiones[0]['state'] = 'working';
      await t.runAsync(c.refrescar);
      await abrir(t);
      await t.tap(find.byTooltip(T.mas));
      await t.pump();
      await t.pump(const Duration(seconds: 1));
      expect(find.text(T.menuInterrumpir), findsOneWidget);
      await t.tap(find.text(T.menuCancelarCtrlC));
      await t.pump();
      await t.pump(const Duration(seconds: 1));
      // Primero pregunta: cancelar no manda nada.
      expect(find.text(T.confirmarCtrlC), findsOneWidget);
      await t.tap(find.text(T.cancelar));
      await t.pump();
      await t.pump(const Duration(seconds: 1));
      expect(_ChatQuieto.teclas, isEmpty);
      await t.tap(find.text(T.menuCancelarCtrlC));
      await t.pump();
      await t.pump(const Duration(seconds: 1));
      await t.tap(find.byKey(const Key('confirmar-accion')));
      await t.pump();
      await t.pump(const Duration(seconds: 1));
      expect(_ChatQuieto.teclas, ['ctrlc'], reason: 'una sola vez');
      expect(
        find.text(T.menuCancelarCtrlC),
        findsNothing,
        reason: 'la hoja se cierra',
      );
    });

    testWidgets('renombrar: cambia el título', (t) async {
      await abrir(t);
      await t.tap(find.byTooltip(T.mas));
      await t.pumpAndSettle();
      await t.tap(find.text(T.menuRenombrar));
      await t.pumpAndSettle();
      await t.enterText(find.byType(TextField).last, 'otro nombre');
      await t.tap(find.text(T.guardar));
      await t.pumpAndSettle();
      expect(api.enviados.last, 'PATCH /api/sessions/s1 {name: otro nombre}');
      expect(find.text('otro nombre'), findsOneWidget);
    });

    testWidgets('mover a workspace', (t) async {
      await abrir(t);
      await t.tap(find.byTooltip(T.mas));
      await t.pumpAndSettle();
      await t.tap(find.text(T.menuMover));
      await t.pumpAndSettle();
      await t.tap(find.text('Initech'));
      await t.pumpAndSettle();
      expect(api.enviados.last, 'PATCH /api/sessions/s1 {workspace: b}');
      expect(
        find.text('Initech'),
        findsOneWidget,
      ); // ahora el workspace del título
    });

    testWidgets(
      'cerrar pide confirmación; al confirmar borra y vuelve a la lista',
      (t) async {
        await abrir(t);
        await t.tap(find.byTooltip(T.mas));
        await t.pumpAndSettle();
        await t.tap(find.text(T.menuCerrar));
        await t.pumpAndSettle();
        expect(find.text(T.confirmarCerrar), findsOneWidget);
        await t.tap(find.text(T.cancelar));
        await t.pumpAndSettle();
        expect(api.enviados.where((e) => e.startsWith('DELETE')), isEmpty);
        await t.tap(find.text(T.menuCerrar));
        await t.pumpAndSettle();
        await t.tap(find.text(T.cerrar));
        await t.pumpAndSettle();
        expect(api.enviados.last, 'DELETE /api/sessions/s1');
        expect(find.text('abrir'), findsOneWidget); // volvió
      },
    );

    testWidgets('reiniciar pide confirmación y cancelar no manda nada', (t) async {
      await abrir(t);
      await t.tap(find.byTooltip(T.mas));
      await t.pumpAndSettle();
      await t.tap(find.text(T.menuReiniciar));
      await t.pumpAndSettle();
      expect(find.text(T.confirmarReiniciar), findsOneWidget);
      await t.tap(find.text(T.cancelar));
      await t.pumpAndSettle();
      expect(api.enviados.where((e) => e.contains('/restart')), isEmpty);
      await t.tap(find.text(T.menuReiniciar));
      await t.pumpAndSettle();
      await t.tap(find.byKey(const Key('confirmar-accion')));
      await t.pumpAndSettle();
      expect(api.enviados.last, 'POST /api/sessions/s1/restart');
    });

    testWidgets('bifurcar abre la sesión nueva', (t) async {
      await abrir(t);
      await t.tap(find.byTooltip(T.mas));
      await t.pumpAndSettle();
      await t.tap(find.text(T.menuBifurcar));
      await t.pumpAndSettle();
      expect(api.enviados.last, 'POST /api/sessions/s1/fork');
      expect(find.text('app-demo (rama)'), findsOneWidget);
    });

    testWidgets('si la acción falla avisa y deja la hoja abierta', (t) async {
      await abrir(t);
      api.falla = true;
      await t.tap(find.byTooltip(T.mas));
      await t.pumpAndSettle();
      await t.tap(find.text(T.menuReiniciar));
      await t.pumpAndSettle();
      await t.tap(find.byKey(const Key('confirmar-accion')));
      await t.pumpAndSettle();
      expect(find.text(T.noSePudo), findsOneWidget);
    });

    testWidgets(
      'sesión detenida: panel con Reabrir y Cerrar, sin caja de texto',
      (t) async {
        api.sesiones[0]['alive'] = false;
        await c.refrescar();
        await abrir(t);
        expect(find.text(T.sesionDetenida), findsOneWidget);
        expect(find.byType(TextField), findsNothing);
        await t.tap(find.text(T.reabrir));
        await t.pumpAndSettle();
        expect(api.enviados.last, 'POST /api/sessions/s1/restart');
        await t.tap(find.text(T.cerrar));
        await t.pumpAndSettle();
        expect(api.enviados.last, 'DELETE /api/sessions/s1');
        expect(find.text('abrir'), findsOneWidget);
      },
    );

    Future<void> cerrarConWorktree(WidgetTester t) async {
      api.sesiones[0]['worktree'] = {'root': '/x/p', 'path': '/x/p-worktrees/bugs-k7x2q', 'branch': 'bugs-k7x2q'};
      await t.runAsync(c.refrescar);
      await abrir(t);
      await t.tap(find.byTooltip(T.mas));
      await t.pumpAndSettle();
      await t.tap(find.text(T.menuCerrar));
      await t.pumpAndSettle();
      await t.tap(find.text(T.cerrar)); // confirma cortar el proceso
      await t.pumpAndSettle();
    }

    testWidgets('con worktree limpio, cerrar pregunta y «Borrar» lo borra sin forzar', (t) async {
      await cerrarConWorktree(t);
      expect(find.text(T.worktreeTitulo), findsOneWidget);
      expect(find.text(T.worktreeLimpio), findsOneWidget);
      await t.tap(find.byKey(const Key('worktree-borrar')));
      await t.pumpAndSettle();
      expect(api.enviados.last, 'DELETE /api/sessions/s1?worktree=remove');
      expect(find.text(T.worktreeBorrado), findsOneWidget);
    });

    testWidgets('con algo sin subir avisa y el botón dice «Borrar igual» (confirma con worktreeForce)', (t) async {
      api.estadoWt = {'exists': true, 'branch': 'bugs-k7x2q', 'dirty': 2, 'unpushed': 1, 'pending': true};
      await cerrarConWorktree(t);
      expect(find.text(T.worktreePendiente(2, 1)), findsOneWidget);
      await t.tap(find.text(T.worktreeBorrarIgual));
      await t.pumpAndSettle();
      expect(api.enviados.last, 'DELETE /api/sessions/s1?worktree=remove&worktreeForce=1');
    });

    testWidgets('«Dejarlo» cierra la sesión y el worktree se queda', (t) async {
      await cerrarConWorktree(t);
      await t.tap(find.byKey(const Key('worktree-dejar')));
      await t.pumpAndSettle();
      expect(api.enviados.last, 'DELETE /api/sessions/s1');
    });

    testWidgets('cancelar en la pregunta del worktree no cierra nada', (t) async {
      await cerrarConWorktree(t);
      await t.tap(find.descendant(of: find.byType(AlertDialog), matching: find.text(T.cancelar)));
      await t.pumpAndSettle();
      expect(api.enviados.where((e) => e.startsWith('DELETE')), isEmpty);
    });
  });
}
