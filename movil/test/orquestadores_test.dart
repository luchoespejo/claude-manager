import 'package:claude_manager_v3/api.dart';
import 'package:claude_manager_v3/controlador.dart';
import 'package:claude_manager_v3/modelos_orq.dart';
import 'package:claude_manager_v3/screens/orq_alta.dart';
import 'package:claude_manager_v3/screens/orq_detalle.dart';
import 'package:claude_manager_v3/screens/orquestadores.dart';
import 'package:claude_manager_v3/textos.dart';
import 'package:claude_manager_v3/theme.dart';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:shared_preferences/shared_preferences.dart';

Map<String, dynamic> _worker(
  String id,
  String nombre,
  String estado, {
  List<Map<String, dynamic>> pendientes = const [],
  String rol = 'Back',
  bool worktree = true,
  int archivos = 2,
}) => {
  'id': id,
  'name': nombre,
  'role': rol,
  'model': 'sonnet',
  'status': estado,
  'turns': 14,
  'maxTurns': 40,
  'tool': 'Edit',
  'files': archivos,
  'pending': pendientes,
  'applied': false,
  'discarded': false,
  'integrated': false,
  'branch': 'cpm/$id',
  'worktree': worktree,
};

Map<String, dynamic> _orq({
  bool viva = true,
  List<Map<String, dynamic>>? workers,
}) => {
  'id': 'o1',
  'name': 'Migración de reportes',
  'profile': 'work',
  'cwd': '/home/x/orquestador',
  'model': 'opus',
  'state': 'working',
  'alive': viva,
  'config': {
    'maxParallel': 3,
    'maxTotal': 4,
    'timeoutSec': 900,
    'maxTurns': 40,
    'quotaPct': 80,
    'maxRounds': 2,
    'folders': ['/home/x/api', '/home/x/web'],
    'roles': ['Back', 'Front'],
    'repos': [
      {
        'path': '/home/x/web',
        'readOnly': true,
        'roles': ['Front'],
      },
    ],
  },
  'workers':
      workers ??
      [
        _worker(
          'w1',
          'migrar-consultas',
          'waiting',
          pendientes: [
            {
              'id': 'a1',
              'tool': 'Bash',
              'summary': 'Bash dotnet ef migrations add AgregarReportes',
              'pattern': 'dotnet ef migrations add',
            },
            {'id': 'a2', 'tool': 'Bash', 'summary': 'Bash go test ./...'},
          ],
        ),
        _worker('w2', 'tests-reportes', 'running', rol: 'Tester'),
      ],
  'runs': [
    {
      'id': 'r1',
      'repo': '/home/x/api',
      'branch': 'cpm/run-1',
      'files': ['a.cs', 'b.cs'],
      'stat': '',
    },
  ],
  'pending': 2,
  'active': 2,
};

class _ApiPc extends Api {
  _ApiPc() {
    base = 'http://100.64.0.1:8790';
    cookie = 'c=1';
  }

  final enviados = <String>[];
  Map<String, dynamic>? orq;

  @override
  Future<dynamic> obtener(String ruta) async {
    if (ruta == '/api/permissions') return [];
    if (ruta == '/api/profiles') {
      return [
        {'name': 'work', 'label': 'Trabajo', 'color': '#fff', 'default': '1'},
        {'name': 'personal', 'label': 'Personal', 'color': '#000'},
      ];
    }
    if (ruta == '/api/usage') {
      return {
        'work': {
          'five_hour': {'pct': 62},
        },
      };
    }
    if (ruta == '/api/m/orch') return orq == null ? [] : [orq];
    if (ruta == '/api/m/orch/library') {
      return {
        'roles': [
          {
            'name': 'Back',
            'description': '',
            'mode': 'edit',
            'model': 'sonnet',
            'effort': 'low',
            'maxTurns': 40,
          },
          {
            'name': 'Tester',
            'description': '',
            'mode': 'test',
            'model': 'haiku',
            'effort': 'low',
            'maxTurns': 25,
          },
        ],
        'limits': {
          'maxParallel': 3,
          'maxTotal': 4,
          'timeoutSec': 900,
          'maxTurns': 40,
          'quotaPct': 80,
          'maxRounds': 2,
          'roles': ['Back', 'Tester'],
        },
      };
    }
    if (ruta.startsWith('/api/profiles/') && ruta.endsWith('/auth')) {
      return {'plan': 'max', 'email': 'yo@mail.com', 'org': ''};
    }
    if (ruta.startsWith('/api/profiles/') && ruta.endsWith('/models')) {
      return {
        'current': 'opus',
        'models': [
          {
            'value': 'opus',
            'label': 'Opus',
            'section': 'main',
            'efforts': ['low', 'medium', 'high'],
            'defaultEffort': 'medium',
          },
          {'value': 'sonnet', 'label': 'Sonnet', 'section': 'main'},
        ],
      };
    }
    if (ruta.startsWith('/api/dirs')) {
      return {
        'path': '/home/x',
        'parent': '/home',
        'dirs': ['uno'],
        'recent': ['/home/x/orquestador'],
      };
    }
    if (ruta.startsWith('/api/m/jira')) throw ApiError(404, 'no');
    return {
      'boot': 'b',
      'workspaces': [
        {'id': 'a', 'name': 'W'},
      ],
      'sessions': [
        {
          'id': 'o1',
          'workspace': 'a',
          'name': 'Migración de reportes',
          'profile': 'work',
          'cwd': '/x',
          'kind': 'claude',
          'alive': true,
          'state': 'working',
        },
      ],
    };
  }

  @override
  Future<dynamic> enviar(String metodo, String ruta, [Object? cuerpo]) async {
    enviados.add('$metodo $ruta ${cuerpo ?? ''}');
    if (ruta.endsWith('/stop')) return {'stopped': 2};
    return {'id': 'nuevo'};
  }
}

Widget _envolver(Widget w) => MaterialApp(theme: buildTheme(), home: w);

Future<Controlador> _controlador(_ApiPc api) async {
  final c = Controlador(api);
  await c.refrescar();
  return c;
}

/// El alta no precarga cuenta ni carpeta: hay que elegirlas para poder seguir.
Future<void> _elegirCuentaYBase(WidgetTester t) async {
  await t.tap(find.byKey(const Key('orq-cuenta')));
  await t.pumpAndSettle();
  await t.tap(find.textContaining('Trabajo'));
  await t.pumpAndSettle();
  await t.tap(find.byKey(const Key('orq-base')));
  await t.pumpAndSettle();
  await t.tap(find.text(T.usarEstaCarpeta));
  await t.pumpAndSettle();
}

/// Agrega la carpeta que ofrece el selector (/home/x): la primera trae los roles por defecto de la PC.
Future<void> _agregarCarpeta(WidgetTester t) async {
  await t.tap(find.byKey(const Key('orq-agregar-carpeta')));
  await t.pumpAndSettle();
  await t.tap(find.text(T.usarEstaCarpeta));
  await t.pumpAndSettle();
}

/// Abre la hoja con los roles de la carpeta /home/x (el paso 2 muestra solo un resumen por carpeta).
Future<void> _abrirRoles(WidgetTester t) async {
  await t.tap(find.byKey(const Key('orq-roles-/home/x')));
  await t.pumpAndSettle();
}

/// Cierra la hoja tocando el velo de afuera.
Future<void> _cerrarHoja(WidgetTester t) async {
  await t.tapAt(const Offset(10, 10));
  await t.pumpAndSettle();
}

void main() {
  setUp(() => SharedPreferences.setMockInitialValues({}));

  group('modelos', () {
    test('queSigue dice qué toca según el momento del orquestador', () {
      Orq o(Map<String, dynamic> j) => Orq.desde(j);
      // permiso pendiente: manda sobre todo lo demás
      var s = queSigue(o(_orq()));
      expect(s.titulo, T.sigueGestionTitulo);
      expect(s.urgente, isTrue);
      // sin permisos y con un worker trabajando: no hay que hacer nada
      s = queSigue(
        o(_orq(workers: [_worker('w2', 'tests', 'running')])..['runs'] = []),
      );
      expect(s.titulo, T.sigueTrabajandoTitulo);
      expect(s.urgente, isFalse);
      // todos terminaron y hay un run con cambios: toca revisar
      s = queSigue(o(_orq(workers: [_worker('w3', 'listo', 'done')])));
      expect(s.titulo, T.sigueRevisarTitulo);
      expect(s.detalle, contains('2 archivos'));
      // sin workers pero con un comando corriendo en la propia sesión: no es «sin pendientes»
      final conFondo = _orq(workers: [])
        ..['runs'] = []
        ..['background'] = [
          {'id': 'bk1', 'desc': 'Correr e2e', 'since': DateTime.now().millisecondsSinceEpoch},
        ];
      s = queSigue(o(conFondo));
      expect(s.titulo, T.sigueFondoTitulo);
      expect(s.detalle, contains('Correr e2e'));
      expect(o(conFondo).trabajando, isTrue);
      // sin workers: hablar con el orquestador
      s = queSigue(o(_orq(workers: [])..['runs'] = []));
      expect(s.titulo, T.sigueInicioTitulo);
      // detenido
      s = queSigue(o(_orq(viva: false)));
      expect(s.titulo, T.sigueDetenidoTitulo);
    });

    test(
      'Orq.desde lee límites, carpetas con su regla, workers y aprobaciones',
      () {
        final o = Orq.desde(_orq());
        expect(o.limites.total, 4);
        expect(o.carpetas.length, 2);
        expect(o.carpetas.last.soloLectura, isTrue);
        expect(o.carpetas.last.roles, ['Front']);
        expect(o.carpetas.first.soloLectura, isFalse);
        expect(o.aprobaciones.length, 2);
        expect(o.aprobaciones.first.worker.nombre, 'migrar-consultas');
        expect(o.aprobaciones.first.aprobacion.sePuedeSiempre, isTrue);
        expect(o.aprobaciones.last.aprobacion.sePuedeSiempre, isFalse);
        expect(o.esperaOk, isTrue);
      },
    );

    test('lo que se pierde al borrar sale de los workers y los runs', () {
      final o = Orq.desde(_orq());
      expect(o.enMarcha, 2);
      expect(o.worktrees, 2);
      expect(o.ramas, 2);
      expect(o.runsSinAplicar, 1);
    });

    test('un worker terminado con cambios sin aplicar es «suelto»', () {
      final t = TrabajadorOrq.desde(_worker('w', 'x', 'done'));
      expect(t.suelto, isTrue);
      expect(
        TrabajadorOrq.desde(_worker('w', 'x', 'done', archivos: 0)).suelto,
        isFalse,
      );
      expect(TrabajadorOrq.desde(_worker('w', 'x', 'running')).suelto, isFalse);
    });

    test('LimitesOrq.aJson usa los nombres que acepta el servidor', () {
      final j = const LimitesOrq(enParalelo: 2, tiempoSeg: 600).aJson();
      expect(j['MaxParallel'], 2);
      expect(j['TimeoutSec'], 600);
      expect(
        j.keys,
        containsAll(['MaxTotal', 'MaxTurns', 'QuotaPct', 'MaxRounds']),
      );
    });
  });

  group('lista', () {
    testWidgets(
      'muestra el orquestador con su estado y las aprobaciones pendientes',
      (t) async {
        final api = _ApiPc()..orq = _orq();
        final c = await _controlador(api);
        await t.pumpWidget(
          _envolver(
            Scaffold(
              body: Orquestadores(
                api: api,
                controlador: c,
                alAbrirChat: (_) {},
              ),
            ),
          ),
        );
        expect(find.text('Migración de reportes'), findsOneWidget);
        expect(find.text(T.orqEspera), findsOneWidget);
        expect(find.text(T.orqAprobaciones(2)), findsOneWidget);
        expect(find.text(T.orqWorkers(2, 4)), findsOneWidget);
        expect(find.text('orquestador · Opus · Trabajo'), findsOneWidget);
        // el filtro «Esperan tu OK» deja el que espera; «Trabajando» también (hay workers activos)
        await t.tap(find.text(T.orqFiltroEsperan));
        await t.pump();
        expect(find.text('Migración de reportes'), findsOneWidget);
        c.dispose();
      },
    );

    testWidgets('sin orquestadores dice cómo crear uno', (t) async {
      final api = _ApiPc();
      final c = await _controlador(api);
      await t.pumpWidget(
        _envolver(
          Scaffold(
            body: Orquestadores(api: api, controlador: c, alAbrirChat: (_) {}),
          ),
        ),
      );
      expect(find.text(T.orqVacio), findsOneWidget);
      c.dispose();
    });

    testWidgets('uno detenido no cuenta como activo', (t) async {
      final api = _ApiPc()..orq = _orq(viva: false, workers: []);
      final c = await _controlador(api);
      await t.pumpWidget(
        _envolver(
          Scaffold(
            body: Orquestadores(api: api, controlador: c, alAbrirChat: (_) {}),
          ),
        ),
      );
      expect(find.text(T.orqResumen(0, 1)), findsOneWidget);
      expect(find.text(T.orqDetenido), findsOneWidget);
      c.dispose();
    });
  });

  group('detalle', () {
    Future<(_ApiPc, Controlador)> abrir(WidgetTester t) async {
      t.view.physicalSize = const Size(900, 2400);
      t.view.devicePixelRatio = 2;
      addTearDown(t.view.reset);
      final api = _ApiPc()..orq = _orq();
      final c = await _controlador(api);
      await t.pumpWidget(
        _envolver(
          OrqDetalle(api: api, controlador: c, id: 'o1', alAbrirChat: (_) {}),
        ),
      );
      return (api, c);
    }

    testWidgets(
      'muestra la primera aprobación con el comando y cuántas esperan detrás',
      (t) async {
        final (_, c) = await abrir(t);
        expect(find.text(T.orqPidePermiso('migrar-consultas')), findsOneWidget);
        expect(
          find.text('dotnet ef migrations add AgregarReportes'),
          findsOneWidget,
        );
        expect(find.textContaining(T.orqMasEnEspera(1)), findsOneWidget);
        expect(find.byKey(const Key('orq-siempre')), findsOneWidget);
        c.dispose();
      },
    );

    testWidgets(
      'Permitir manda allow sin always; Permitir siempre manda always',
      (t) async {
        final (api, c) = await abrir(t);
        await t.tap(find.byKey(const Key('orq-permitir')));
        await t.pump();
        expect(api.enviados.last, contains('POST /api/jobs/w1/answer'));
        expect(api.enviados.last, contains('approval: a1'));
        expect(api.enviados.last, contains('allow: true'));
        expect(api.enviados.last, isNot(contains('always')));
        await t.tap(find.byKey(const Key('orq-siempre')));
        await t.pump();
        expect(api.enviados.last, contains('always: true'));
        c.dispose();
      },
    );

    testWidgets('Denegar manda allow false', (t) async {
      final (api, c) = await abrir(t);
      await t.tap(find.byKey(const Key('orq-denegar')));
      await t.pump();
      expect(api.enviados.last, contains('allow: false'));
      c.dispose();
    });

    testWidgets('Parar todo corta los workers y avisa cuántos', (t) async {
      final (api, c) = await abrir(t);
      await t.tap(find.byKey(const Key('orq-parar')));
      await t.pumpAndSettle();
      // Cancelar el diálogo no corta nada.
      expect(find.text(T.orqConfirmarParar), findsOneWidget);
      await t.tap(find.text(T.cancelar));
      await t.pumpAndSettle();
      expect(api.enviados.where((e) => e.contains('/stop')), isEmpty);
      await t.tap(find.byKey(const Key('orq-parar')));
      await t.pumpAndSettle();
      await t.tap(find.byKey(const Key('confirmar-accion')));
      await t.pumpAndSettle();
      expect(api.enviados.last, 'POST /api/orch/o1/stop ');
      expect(find.text(T.orqParados(2)), findsOneWidget);
      c.dispose();
    });

    testWidgets('Aplicar un run pide confirmar antes de mandarlo', (t) async {
      final (api, c) = await abrir(t);
      await t.scrollUntilVisible(
        find.byKey(const Key('orq-aplicar')),
        200,
        scrollable: find.byType(Scrollable).first,
      );
      await t.ensureVisible(find.byKey(const Key('orq-aplicar')));
      await t.pumpAndSettle();
      await t.tap(find.byKey(const Key('orq-aplicar')));
      await t.pumpAndSettle();
      expect(find.text(T.orqConfirmarAplicar), findsOneWidget);
      expect(api.enviados.where((e) => e.contains('/apply')), isEmpty);
      await t.tap(
        find.descendant(
          of: find.byType(AlertDialog),
          matching: find.text(T.orqAplicar),
        ),
      );
      await t.pumpAndSettle();
      expect(api.enviados.last, 'POST /api/runs/r1/apply ');
      c.dispose();
    });

    testWidgets('Dejar como rama manda el nombre y avisa la rama', (t) async {
      final (api, c) = await abrir(t);
      await t.scrollUntilVisible(
        find.byKey(const Key('orq-entregar')),
        200,
        scrollable: find.byType(Scrollable).first,
      );
      await t.ensureVisible(find.byKey(const Key('orq-entregar')));
      await t.pumpAndSettle();
      await t.tap(find.byKey(const Key('orq-entregar')));
      await t.pumpAndSettle();
      await t.enterText(
        find.byKey(const Key('orq-rama-nombre')),
        'feat/WEB-9-prueba',
      );
      await t.tap(find.byKey(const Key('orq-rama-ok')));
      await t.pumpAndSettle();
      expect(api.enviados.last, contains('POST /api/runs/r1/deliver'));
      expect(api.enviados.last, contains('feat/WEB-9-prueba'));
      c.dispose();
    });

    testWidgets('Por área muestra cada rol con el estado de su worker', (
      t,
    ) async {
      final (_, c) = await abrir(t);
      expect(find.text(T.orqPorArea), findsOneWidget);
      // Back espera permiso, Front todavía no tiene worker
      expect(find.text(T.orqSinAsignar), findsOneWidget);
      c.dispose();
    });
  });

  group('límites y estado de carga', () {
    testWidgets('Guardar límites se habilita solo si algo cambió', (t) async {
      t.view.physicalSize = const Size(900, 2400);
      t.view.devicePixelRatio = 2;
      addTearDown(t.view.reset);
      final api = _ApiPc()..orq = _orq();
      final c = await _controlador(api);
      await t.pumpWidget(
        _envolver(
          OrqDetalle(api: api, controlador: c, id: 'o1', alAbrirChat: (_) {}),
        ),
      );
      await t.tap(find.byTooltip(T.orqMenu));
      await t.pumpAndSettle();
      await t.tap(find.text(T.orqLimites));
      await t.pumpAndSettle();
      final guardar = find.widgetWithText(FilledButton, T.orqGuardar);
      expect(t.widget<FilledButton>(guardar).onPressed, isNull);
      final barra = t.widget<Slider>(find.byType(Slider).last);
      barra.onChanged!(barra.value == barra.max ? barra.min : barra.max);
      await t.pump();
      expect(t.widget<FilledButton>(guardar).onPressed, isNotNull);
      c.dispose();
    });

    testWidgets('mientras no llegó nada de la PC muestra carga, no «borrado»', (
      t,
    ) async {
      final c = Controlador(_ApiPc());
      await t.pumpWidget(
        _envolver(
          OrqDetalle(
            api: _ApiPc(),
            controlador: c,
            id: 'o1',
            alAbrirChat: (_) {},
          ),
        ),
      );
      expect(find.text(T.orqBorrado), findsNothing);
      expect(find.byType(CircularProgressIndicator), findsOneWidget);
      c.dispose();
    });
  });

  group('borrar', () {
    testWidgets('exige escribir el nombre y manda el borrado con force', (
      t,
    ) async {
      t.view.physicalSize = const Size(900, 2400);
      t.view.devicePixelRatio = 2;
      addTearDown(t.view.reset);
      final api = _ApiPc()..orq = _orq();
      final c = await _controlador(api);
      await t.pumpWidget(
        _envolver(
          OrqDetalle(api: api, controlador: c, id: 'o1', alAbrirChat: (_) {}),
        ),
      );
      await t.tap(find.byTooltip(T.orqMenu));
      await t.pumpAndSettle();
      await t.tap(find.text(T.orqBorrar));
      await t.pumpAndSettle();
      expect(
        find.text(T.orqBorrarTitulo('Migración de reportes')),
        findsOneWidget,
      );
      final boton = find.byKey(const Key('orq-borrar-todo'));
      expect(t.widget<FilledButton>(boton).onPressed, isNull);
      await t.enterText(
        find.byKey(const Key('orq-borrar-nombre')),
        'otro nombre',
      );
      await t.pump();
      expect(t.widget<FilledButton>(boton).onPressed, isNull);
      await t.enterText(
        find.byKey(const Key('orq-borrar-nombre')),
        'Migración de reportes',
      );
      await t.pump();
      expect(t.widget<FilledButton>(boton).onPressed, isNotNull);
      await t.tap(boton);
      await t.pumpAndSettle();
      expect(api.enviados.last, 'DELETE /api/sessions/o1?force=1 ');
      c.dispose();
    });
  });

  group('alta', () {
    testWidgets(
      'tres pasos y crea el orquestador con roles, carpetas y límites',
      (t) async {
        t.view.physicalSize = const Size(900, 2400);
        t.view.devicePixelRatio = 2;
        addTearDown(t.view.reset);
        final api = _ApiPc();
        final c = await _controlador(api);
        await t.pumpWidget(_envolver(OrqAlta(api: api, controlador: c)));
        await t.pumpAndSettle();

        // paso 1: sin nombre no se puede seguir
        expect(find.byKey(const Key('orq-paso-1')), findsOneWidget);
        expect(
          t
              .widget<FilledButton>(find.byKey(const Key('orq-siguiente')))
              .onPressed,
          isNull,
        );
        await t.enterText(find.byKey(const Key('orq-nombre')), 'Mi corrida');
        await t.pump();
        await _elegirCuentaYBase(t);
        await t.tap(find.byKey(const Key('orq-siguiente')));
        await t.pumpAndSettle();

        // paso 2: sin carpetas no hay roles; la primera que se agrega trae los roles que la PC marca por defecto
        expect(find.byKey(const Key('orq-paso-2')), findsOneWidget);
        expect(
          t
              .widget<FilledButton>(find.byKey(const Key('orq-siguiente')))
              .onPressed,
          isNull,
        );
        await _agregarCarpeta(t);
        // el paso muestra un resumen de dos líneas; el detalle está en la hoja
        expect(find.textContaining('Roles: Back, Tester'), findsOneWidget);
        await _abrirRoles(t);
        expect(
          t
              .widget<Checkbox>(
                find.byKey(const Key('orq-acceso-/home/x-Back')),
              )
              .value,
          isTrue,
        );
        expect(
          t
              .widget<Checkbox>(
                find.byKey(const Key('orq-acceso-/home/x-Tester')),
              )
              .value,
          isTrue,
        );
        await _cerrarHoja(t);
        await t.tap(find.byKey(const Key('orq-siguiente')));
        await t.pumpAndSettle();

        // paso 3: resumen y crear
        expect(find.byKey(const Key('orq-paso-3')), findsOneWidget);
        expect(find.text('Mi corrida'), findsWidgets);
        await t.scrollUntilVisible(
          find.text(T.orqResumenTitulo),
          200,
          scrollable: find.byType(Scrollable).first,
        );
        await t.tap(find.byKey(const Key('orq-siguiente')));
        await t.pumpAndSettle();

        final envio = api.enviados.last;
        expect(envio, startsWith('POST /api/sessions '));
        expect(envio, contains('name: Mi corrida'));
        expect(envio, contains('cwd: /home/x'));
        expect(envio, contains('coordinator: true'));
        expect(envio, contains('roles: [Back, Tester]'));
        expect(envio, contains('maxTotal: 4'));
        c.dispose();
      },
    );

    testWidgets(
      'el mismo rol edita en una carpeta y solo lee en otra: viaja como access',
      (t) async {
        t.view.physicalSize = const Size(900, 2400);
        t.view.devicePixelRatio = 2;
        addTearDown(t.view.reset);
        final api = _ApiPc();
        final c = await _controlador(api);
        await t.pumpWidget(_envolver(OrqAlta(api: api, controlador: c)));
        await t.pumpAndSettle();
        await t.enterText(find.byKey(const Key('orq-nombre')), 'Acceso');
        await t.pump();
        await _elegirCuentaYBase(t);
        await t.tap(find.byKey(const Key('orq-siguiente')));
        await t.pumpAndSettle();

        // la carpeta nueva trae Back y Tester editando; Back pasa a solo leer con su interruptor
        await _agregarCarpeta(t);
        await _abrirRoles(t);
        await t.tap(find.byKey(const Key('orq-edita-/home/x-Back')));
        await t.pumpAndSettle();
        expect(find.text(T.orqSoloLee), findsWidgets);
        await _cerrarHoja(t);
        expect(find.textContaining('Back (solo lee), Tester'), findsOneWidget);

        await t.tap(find.byKey(const Key('orq-siguiente')));
        await t.pumpAndSettle();
        await t.scrollUntilVisible(
          find.text(T.orqResumenTitulo),
          200,
          scrollable: find.byType(Scrollable).first,
        );
        await t.tap(find.byKey(const Key('orq-siguiente')));
        await t.pumpAndSettle();
        final envio = api.enviados.last;
        expect(envio, contains('access: {Back: read, Tester: edit}'));
        expect(envio, contains('roles: [Back, Tester]'));
        c.dispose();
      },
    );

    testWidgets('desmarcar todos los roles frena el paso 2', (t) async {
      t.view.physicalSize = const Size(900, 2400);
      t.view.devicePixelRatio = 2;
      addTearDown(t.view.reset);
      final api = _ApiPc();
      final c = await _controlador(api);
      await t.pumpWidget(_envolver(OrqAlta(api: api, controlador: c)));
      await t.pumpAndSettle();
      await t.enterText(find.byKey(const Key('orq-nombre')), 'x');
      await t.pump();
      await _elegirCuentaYBase(t);
      await t.tap(find.byKey(const Key('orq-siguiente')));
      await t.pumpAndSettle();
      await _agregarCarpeta(t);
      await _abrirRoles(t);
      await t.tap(find.byKey(const Key('orq-acceso-/home/x-Back')));
      await t.tap(find.byKey(const Key('orq-acceso-/home/x-Tester')));
      await _cerrarHoja(t);
      expect(
        t
            .widget<FilledButton>(find.byKey(const Key('orq-siguiente')))
            .onPressed,
        isNull,
      );
      c.dispose();
    });
  });
}
