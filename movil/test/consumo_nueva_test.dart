import 'package:claude_manager_v3/api.dart';
import 'package:claude_manager_v3/controlador.dart';
import 'package:claude_manager_v3/modelos.dart';
import 'package:claude_manager_v3/screens/ajustes.dart';
import 'package:claude_manager_v3/screens/consumo.dart';
import 'package:claude_manager_v3/screens/nueva_sesion.dart';
import 'package:claude_manager_v3/seguridad.dart';
import 'package:claude_manager_v3/textos.dart';
import 'package:claude_manager_v3/theme.dart';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:shared_preferences/shared_preferences.dart';

/// Api que responde lo que la PC respondería para cuentas, consumo, carpetas y modelos, y anota lo que se le manda.
class _ApiPc extends Api {
  _ApiPc() {
    base = 'http://100.64.0.1:8790';
    cookie = 'c=1';
  }

  final enviados = <String>[];
  final pedidos = <String>[];
  Object? consumo;
  bool fallaAlCrear = false;
  bool soloUna = false;
  bool esRepo = false;

  @override
  Future<dynamic> obtener(String ruta) async {
    if (ruta == '/api/permissions') return [];
    if (ruta == '/api/profiles' && soloUna) {
      return [
        {'name': 'work', 'label': 'Work', 'color': '#fff', 'default': '1'},
      ];
    }
    if (ruta == '/api/profiles') {
      return [
        {'name': 'work', 'label': 'Work', 'color': '#fff', 'default': '1'},
        {'name': 'personal', 'label': 'Personal', 'color': '#000'},
      ];
    }
    if (ruta == '/api/usage') return consumo ?? {};
    pedidos.add(ruta);
    if (ruta.startsWith('/api/profiles/') && ruta.endsWith('/auth')) {
      return ruta.contains('/personal/')
          ? {'plan': 'pro', 'email': 'otro@mail.com', 'org': 'Acme'}
          : {
              'plan': 'max',
              'email': 'yo@mail.com',
              'org': "yo@mail.com's Organization",
            };
    }
    if (ruta.startsWith('/api/profiles/') && ruta.endsWith('/models')) {
      if (ruta.contains('/personal/')) {
        return {
          'current': 'haiku',
          'models': [
            {'value': 'haiku', 'label': 'Haiku', 'section': 'main'},
          ],
        };
      }
      return {
        'current': 'opus',
        'models': [
          {
            'value': 'opus',
            'label': 'Opus',
            'section': 'main',
            'description': 'El más capaz',
            'context': 1000000,
            'maxOutput': 64000,
            'efforts': ['low', 'medium', 'high'],
            'defaultEffort': 'medium',
          },
          {
            'value': 'sonnet',
            'label': 'Sonnet',
            'section': 'main',
            'efforts': ['low', 'medium', 'high'],
            'defaultEffort': 'medium',
            'fast': true,
          },
          {'value': 'haiku', 'label': 'Haiku', 'section': 'main'},
          {'value': 'viejo', 'label': 'Viejo', 'section': 'overflow'},
        ],
      };
    }
    if (ruta.startsWith('/api/m/chats')) {
      // Dos páginas: con offset=0 vienen dos conversaciones; con offset=2, una más; después, nada.
      final cuenta = Uri.parse(ruta).queryParameters['profile'] ?? '';
      final carpeta = Uri.parse(ruta).queryParameters['cwd'] ?? '';
      final offset = int.parse(Uri.parse(ruta).queryParameters['offset'] ?? '0');
      final todas = [
        {'id': 'c1', 'title': 'Arreglar el login', 'at': 1900000000, 'path': '/home/x/proy', 'name': 'proy', 'profile': 'work'},
        {'id': 'c2', 'title': 'Idea del informe', 'at': 1800000000, 'path': '/home/x/otro', 'name': 'otro', 'profile': 'personal'},
        {'id': 'c3', 'title': '', 'at': 1700000000, 'path': '/home/x/otro', 'name': 'otro', 'profile': 'work'},
      ].where((c) => cuenta.isEmpty || c['profile'] == cuenta)
          .where((c) => carpeta.isEmpty || c['path'] == carpeta)
          .toList();
      return offset >= todas.length ? [] : todas.skip(offset).take(2).toList();
    }
    if (ruta.startsWith('/api/repo')) {
      return esRepo
          ? {'repo': true, 'root': '/home/x/proy', 'branch': 'main'}
          : {'repo': false};
    }
    if (ruta.startsWith('/api/dirs')) {
      final sub = ruta.contains('path=')
          ? Uri.decodeQueryComponent(ruta.split('path=')[1])
          : '/home/x';
      return {
        'path': sub,
        'parent': '/home',
        'dirs': ['uno', 'dos'],
        'recent': ['/home/x/proy', '/home/x/otro'],
      };
    }
    return {
      'boot': 'b',
      'workspaces': [
        {'id': 'a', 'name': 'W'},
        if (!soloUna) {'id': 'b', 'name': 'Otro workspace'},
      ],
      'sessions': [
        {
          'id': 's1',
          'workspace': 'a',
          'name': 'trabaja',
          'profile': 'work',
          'cwd': '/x',
          'kind': 'claude',
          'alive': true,
          'state': 'working',
          'status': {'context': 42},
        },
      ],
    };
  }

  @override
  Future<dynamic> enviar(String metodo, String ruta, [Object? cuerpo]) async {
    enviados.add('$metodo $ruta ${cuerpo ?? ''}');
    if (fallaAlCrear) throw ApiError(400, 'la carpeta no existe');
    return {'id': 'nueva'};
  }
}

class _Huella implements Huella {
  @override
  Future<bool> disponible() async => true;
  @override
  Future<bool> pedir(String motivo) async => true;
}

Seguridad _seg() => Seguridad(huella: _Huella());

Widget _envolver(Widget w) => MaterialApp(theme: buildTheme(), home: w);

void main() {
  setUp(() => SharedPreferences.setMockInitialValues({}));

  group('funciones de consumo', () {
    final t0 = DateTime(2026, 10, 21, 12);
    test('enCuanto: minutos, horas, días y ya vencido', () {
      expect(
        enCuanto(t0.add(const Duration(minutes: 40)), ahora: t0),
        '40 min',
      );
      expect(
        enCuanto(t0.add(const Duration(hours: 3, minutes: 5)), ahora: t0),
        '3 h 05 min',
      );
      expect(
        enCuanto(
          t0.add(const Duration(days: 2, hours: 5, minutes: 10)),
          ahora: t0,
        ),
        '2 d 5 h',
      );
      expect(
        enCuanto(t0.subtract(const Duration(minutes: 1)), ahora: t0),
        'ya se renovó',
      );
    });
    test('colorDeUso: verde, aviso desde 70 y alerta desde 90', () {
      expect(colorDeUso(10), C.ok);
      expect(colorDeUso(70), C.warn);
      expect(colorDeUso(89.9), C.warn);
      expect(colorDeUso(90), C.bad);
    });
    test('Sesion.desde lee la conversación abierta y el contexto usado', () {
      final s = Sesion.desde({
        'id': 'a',
        'claudeSession': 'abc',
        'status': {'context': 61},
      });
      expect(s.conversacion, 'abc');
      expect(s.contexto, 61);
      final sin = Sesion.desde({'id': 'b'});
      expect(sin.conversacion, '');
      expect(sin.contexto, isNull);
    });
    test('Ventana.desde acepta segundos como número, como texto y fecha ISO; rechaza lo que no es ventana', () {
      expect(
        Ventana.desde({'pct': 15, 'resets_at': 1800000000})!.renueva,
        DateTime.fromMillisecondsSinceEpoch(1800000000000),
      );
      expect(
        Ventana.desde({'pct': 15, 'resets_at': '1800000000'})!.renueva,
        DateTime.fromMillisecondsSinceEpoch(1800000000000),
      );
      expect(
        Ventana.desde({'pct': 15, 'resets_at': '2030-01-01T00:00:00Z'})!
            .renueva,
        isNotNull,
      );
      expect(Ventana.desde({'pct': 15})!.renueva, isNull);
      expect(Ventana.desde({'resets_at': 1}), isNull);
      expect(Ventana.desde('x'), isNull);
    });
  });

  group('Consumo', () {
    testWidgets(
      'muestra cada cuenta con sus ventanas y las sesiones trabajando',
      (t) async {
        final api = _ApiPc()
          ..consumo = {
            'work': {
              'five_hour': {
                'pct': 15,
                'resets_at':
                    DateTime.now()
                        .add(const Duration(hours: 3))
                        .millisecondsSinceEpoch ~/
                    1000,
              },
              'seven_day': {'pct': 54},
              'at': DateTime.now().millisecondsSinceEpoch ~/ 1000,
            },
          };
        final c = Controlador(api);
        await t.runAsync(c.refrescar);
        await t.pumpWidget(
          _envolver(
            Scaffold(
              body: Consumo(
                controlador: c,
                alDesvincular: () {},
                seguridad: _seg(),
              ),
            ),
          ),
        );
        expect(find.text('Work'), findsOneWidget);
        expect(find.text('Personal'), findsOneWidget);
        expect(find.text('15%'), findsOneWidget);
        expect(find.text('54%'), findsOneWidget);
        // La cuenta sin datos lo dice en vez de mostrar 0 %.
        expect(find.text(T.sinDatosConsumo), findsOneWidget);
        expect(find.text('trabaja'), findsOneWidget);
        expect(find.text('${T.contexto} 42%'), findsOneWidget);
        expect(find.text(T.costoTokens), findsOneWidget);
      },
    );

    testWidgets(
      'una ventana vencida cuenta como 0 %, no el valor del período anterior',
      (t) async {
        final api = _ApiPc()
          ..consumo = {
            'work': {
              'five_hour': {
                'pct': 88,
                'resets_at':
                    DateTime.now()
                        .subtract(const Duration(hours: 1))
                        .millisecondsSinceEpoch ~/
                    1000,
              },
            },
          };
        final c = Controlador(api);
        await t.runAsync(c.refrescar);
        await t.pumpWidget(
          _envolver(
            Scaffold(
              body: Consumo(
                controlador: c,
                alDesvincular: () {},
                seguridad: _seg(),
              ),
            ),
          ),
        );
        expect(find.text('88%'), findsNothing);
        expect(find.text('0%'), findsOneWidget);
      },
    );

    testWidgets('Costo de tokens abre el aviso de «en desarrollo»', (t) async {
      final c = Controlador(_ApiPc());
      await t.runAsync(c.refrescar);
      await t.pumpWidget(
        _envolver(
          Scaffold(
            body: Consumo(
              controlador: c,
              alDesvincular: () {},
              seguridad: _seg(),
            ),
          ),
        ),
      );
      await t.tap(find.text(T.costoTokens));
      await t.pumpAndSettle();
      expect(find.text(T.costoTokensPendiente), findsOneWidget);
    });
  });

  group('Ajustes', () {
    testWidgets(
      'muestra la dirección y desvincular pide confirmación antes de borrar la clave',
      (t) async {
        t.view
          ..physicalSize = const Size(800, 2600)
          ..devicePixelRatio = 1;
        addTearDown(t.view.reset);
        final api = _ApiPc();
        final c = Controlador(api);
        await t.runAsync(c.refrescar);
        var avisado = false;
        await t.pumpWidget(
          _envolver(
            Builder(
              builder: (context) => TextButton(
                onPressed: () => Navigator.of(context).push(
                  MaterialPageRoute<void>(
                    builder: (_) => Ajustes(
                      controlador: c,
                      alDesvincular: () => avisado = true,
                      seguridad: _seg(),
                    ),
                  ),
                ),
                child: const Text('ir'),
              ),
            ),
          ),
        );
        await t.tap(find.text('ir'));
        await t.pumpAndSettle();
        expect(find.text('100.64.0.1:8790'), findsOneWidget);
        // Cancelar no toca nada.
        await t.tap(find.text(T.desvincular));
        await t.pumpAndSettle();
        await t.tap(find.text(T.cancelar));
        await t.pumpAndSettle();
        expect(api.cookie, 'c=1');
        expect(avisado, isFalse);
        // Confirmar borra la clave y avisa.
        await t.tap(find.text(T.desvincular));
        await t.pumpAndSettle();
        await t.tap(
          find.descendant(
            of: find.byType(AlertDialog),
            matching: find.text(T.desvincular),
          ),
        );
        await t.pumpAndSettle();
        expect(api.cookie, '');
        expect(avisado, isTrue);
      },
    );
  });

  group('Ajustes con varias PC', () {
    testWidgets('lista las PC, cambia a otra tocándola y avisa', (t) async {
      t.view
        ..physicalSize = const Size(800, 2600)
        ..devicePixelRatio = 1;
      addTearDown(t.view.reset);
      final api = _ApiPc();
      const otra = Host('http://100.64.0.2:8790', 'c=2');
      api.hosts = [Host(api.base, api.cookie), otra];
      final c = Controlador(api);
      await t.runAsync(c.refrescar);
      var cambio = 0;
      await t.pumpWidget(
        _envolver(
          Builder(
            builder: (context) => TextButton(
              onPressed: () => Navigator.of(context).push(
                MaterialPageRoute<void>(
                  builder: (_) => Ajustes(
                    controlador: c,
                    alDesvincular: () {},
                    alCambiarHost: () => cambio++,
                    seguridad: _seg(),
                  ),
                ),
              ),
              child: const Text('ir'),
            ),
          ),
        ),
      );
      await t.tap(find.text('ir'));
      await t.pumpAndSettle();
      expect(find.text('100.64.0.1:8790'), findsOneWidget);
      expect(find.text('100.64.0.2:8790'), findsOneWidget);
      expect(find.byKey(const Key('agregar-pc')), findsOneWidget);
      await t.tap(find.text('100.64.0.2:8790'));
      await t.pumpAndSettle();
      expect(api.base, otra.base);
      expect(api.cookie, 'c=2');
      expect(cambio, 1);
    });
  });

  group('Nueva sesión', () {
    Future<_ApiPc> abrir(
      WidgetTester t, {
      bool falla = false,
      bool repo = false,
      TarjetaJira? tarjeta,
    }) async {
      // Pantalla alta: la lista construye solo lo visible y el formulario ahora es largo.
      t.view
        ..physicalSize = const Size(800, 2600)
        ..devicePixelRatio = 1;
      addTearDown(t.view.reset);
      final api = _ApiPc()
        ..fallaAlCrear = falla
        ..esRepo = repo;
      final c = Controlador(api);
      await t.runAsync(c.refrescar);
      await t.pumpWidget(
        _envolver(
          NuevaSesion(
            api: api,
            controlador: c,
            tarjeta: tarjeta,
            cuentaJira: tarjeta == null ? null : 'a1',
          ),
        ),
      );
      await t.runAsync(
        () => Future<void>.delayed(const Duration(milliseconds: 50)),
      );
      await t.pump();
      return api;
    }

    /// Elige lo que la pantalla ya no precarga: la cuenta «Work», la carpeta reciente «proy» y, si hay que elegirlo, el
    /// workspace «Otro workspace».
    Future<void> completar(WidgetTester t, {bool workspace = true}) async {
      await t.tap(find.byKey(const Key('campo-cuenta')));
      await t.pumpAndSettle();
      await t.tap(find.text('Work · por defecto · Max'));
      await t.runAsync(
        () => Future<void>.delayed(const Duration(milliseconds: 50)),
      );
      await t.pumpAndSettle();
      await t.tap(find.text('proy'));
      await t.pump();
      if (workspace) {
        await t.tap(find.byKey(const Key('campo-workspace')));
        await t.pumpAndSettle();
        await t.tap(find.text('Otro workspace'));
        await t.pumpAndSettle();
      }
    }

    Future<void> crear(WidgetTester t) async {
      await t.ensureVisible(find.text(T.abrirSesion));
      await t.runAsync(() async {
        await t.tap(find.text(T.abrirSesion));
        await Future<void>.delayed(const Duration(milliseconds: 50));
      });
      await t.pumpAndSettle();
    }

    testWidgets('la cuenta es un selector que muestra plan y correo', (
      t,
    ) async {
      await abrir(t);
      await t.tap(find.byKey(const Key('campo-cuenta')));
      await t.pumpAndSettle();
      expect(find.text('Personal · Pro'), findsOneWidget);
      expect(find.text('otro@mail.com · Acme'), findsOneWidget);
      await t.tap(find.text('Work · por defecto · Max'));
      await t.pumpAndSettle();
      // El correo de una cuenta personal («<correo>'s Organization») no repite la organización.
      expect(find.text('yo@mail.com'), findsOneWidget);
      expect(find.text("yo@mail.com's Organization"), findsNothing);
    });

    testWidgets(
      'no precarga cuenta, carpeta ni workspace: hay que elegirlos para poder abrir',
      (t) async {
        await abrir(t);
        expect(find.text(T.elegiCuenta), findsOneWidget);
        expect(find.text(T.elegiCarpeta), findsOneWidget);
        expect(find.text(T.elegiWorkspace), findsOneWidget);
        // Sin cuenta no se ofrece el modelo: no hay catálogo que mostrar.
        expect(find.byKey(const Key('campo-modelo')), findsNothing);
        FilledButton boton() => t.widget<FilledButton>(
          find.widgetWithText(FilledButton, T.abrirSesion),
        );
        expect(boton().onPressed, isNull);
        await completar(t, workspace: false);
        // Con dos workspaces falta elegir uno.
        expect(boton().onPressed, isNull);
        await t.tap(find.byKey(const Key('campo-workspace')));
        await t.pumpAndSettle();
        await t.tap(find.text('W'));
        await t.pumpAndSettle();
        expect(boton().onPressed, isNotNull);
      },
    );

    testWidgets(
      'con una sola cuenta y un solo workspace quedan elegidos sin tocar nada',
      (t) async {
        t.view
          ..physicalSize = const Size(800, 2600)
          ..devicePixelRatio = 1;
        addTearDown(t.view.reset);
        final api = _ApiPc()..soloUna = true;
        final c = Controlador(api);
        await t.runAsync(c.refrescar);
        await t.pumpWidget(_envolver(NuevaSesion(api: api, controlador: c)));
        await t.runAsync(
          () => Future<void>.delayed(const Duration(milliseconds: 50)),
        );
        await t.pump();
        expect(find.text(T.elegiCuenta), findsNothing);
        expect(find.byKey(const Key('campo-workspace')), findsNothing);
      },
    );

    testWidgets(
      'manda cuenta, carpeta, modelo, pensamiento, arranque, nombre y workspace',
      (t) async {
        final api = await abrir(t);
        await completar(t);
        expect(find.text('…/x/proy'), findsOneWidget);
        // Sin elegir nada: por defecto, con el modelo de hoy y su descripción.
        expect(find.text('Por defecto (hoy: Opus)'), findsOneWidget);
        expect(
          find.text('El más capaz · contexto 1M · salida máx. 64k'),
          findsOneWidget,
        );
        expect(find.text('por defecto (medio)'), findsOneWidget);

        await t.tap(find.byKey(const Key('campo-modelo')));
        await t.pumpAndSettle();
        // El modelo «overflow» va en su propia sección.
        expect(find.text(T.masModelos.toUpperCase()), findsOneWidget);
        expect(find.text('Viejo'), findsOneWidget);
        await t.tap(find.text('Sonnet'));
        await t.pumpAndSettle();
        expect(find.text('modo rápido'), findsOneWidget);

        // «Por defecto» es un interruptor aparte de la barra: la barra solo aparece al apagarlo.
        expect(find.byKey(const Key('pensamiento')), findsNothing);
        await t.tap(find.byKey(const Key('pensamiento-defecto')));
        await t.pump();
        expect(find.byKey(const Key('pensamiento-nivel')), findsOneWidget);
        t.widget<Slider>(find.byKey(const Key('pensamiento'))).onChanged!(2);
        await t.pump();
        expect(find.text('alto'), findsWidgets);

        await t.tap(find.text(T.arranqueLiviano));
        await t.pump();
        expect(find.textContaining('de a uno'), findsOneWidget);

        await t.enterText(find.byType(TextField), 'Mi sesión');

        await crear(t);
        final post = api.enviados.single;
        expect(post, contains('POST /api/sessions'));
        expect(post, contains('kind: claude'));
        expect(post, contains('profile: work'));
        expect(post, contains('cwd: /home/x/proy'));
        expect(post, contains('model: sonnet'));
        expect(post, contains('effort: high'));
        expect(post, contains('runtime: lean'));
        expect(post, contains('name: Mi sesión'));
        expect(post, contains('workspace: b'));
      },
    );

    testWidgets(
      'con una tarjeta abre por la ruta de Jira, sin modelo ni arranque y con el nombre de la tarjeta',
      (t) async {
        final api = await abrir(
          t,
          tarjeta: TarjetaJira(
            clave: 'PROY-707',
            titulo: 'Mensaje claro al revocar',
            estado: 'Por hacer',
            categoria: 'todo',
            prioridad: 'Alta',
            tipo: 'Bug',
            proyecto: 'Sitio web',
            url: 'https://x.atlassian.net/browse/PROY-707',
          ),
        );
        expect(find.byKey(const Key('tarjeta-elegida')), findsOneWidget);
        expect(find.byKey(const Key('campo-modelo')), findsNothing);
        expect(find.text(T.tipo), findsNothing);
        await completar(t);
        await crear(t);
        final post = api.enviados.single;
        expect(post, contains('POST /api/m/jira/open'));
        expect(post, contains('account: a1'));
        expect(post, contains('key: PROY-707'));
        expect(post, contains('name: PROY-707 · Mensaje claro al revocar'));
        expect(post, isNot(contains('model')));
        expect(post, isNot(contains('prompt')));
        expect(post, isNot(contains('/api/sessions')));
      },
    );

    testWidgets(
      'retomar un chat: lista todas las cuentas, filtra, pagina y abre una sola sesión con la cuenta y la carpeta del chat',
      (t) async {
        final api = await abrir(t);
        await t.tap(find.byKey(const Key('retomar-chat')));
        await t.runAsync(
          () => Future<void>.delayed(const Duration(milliseconds: 50)),
        );
        await t.pumpAndSettle();
        // Sin cuenta elegida arriba: salen las de todas, cada una con su cuenta.
        expect(find.text('Arreglar el login'), findsOneWidget);
        expect(find.text('Idea del informe'), findsOneWidget);
        expect(find.textContaining('Personal'), findsWidgets);

        // «Ver más» pide la página siguiente.
        await t.tap(find.byKey(const Key('chats-ver-mas')));
        await t.runAsync(
          () => Future<void>.delayed(const Duration(milliseconds: 50)),
        );
        await t.pumpAndSettle();
        expect(find.text(T.chatSinTexto), findsOneWidget);
        expect(api.pedidos, contains('/api/m/chats?profile=&offset=2'));

        // El filtro recorta por cuenta y vuelve a pedir desde el principio.
        await t.tap(find.byKey(const Key('filtro-personal')));
        await t.runAsync(
          () => Future<void>.delayed(const Duration(milliseconds: 50)),
        );
        await t.pumpAndSettle();
        expect(find.text('Idea del informe'), findsOneWidget);
        expect(find.text('Arreglar el login'), findsNothing);
        expect(api.pedidos, contains('/api/m/chats?profile=personal&offset=0'));

        // Elegir una crea UNA sesión con --resume, en la carpeta y con la cuenta del chat.
        await t.tap(find.text('Idea del informe'));
        await t.runAsync(
          () => Future<void>.delayed(const Duration(milliseconds: 50)),
        );
        await t.pumpAndSettle();
        final post = api.enviados.single;
        expect(post, contains('POST /api/sessions'));
        expect(post, contains('resume: c2'));
        expect(post, contains('profile: personal'));
        expect(post, contains('cwd: /home/x/otro'));
        expect(post, contains('kind: claude'));
      },
    );

    testWidgets(
      'al elegir una carpeta con historial avisa y deja retomar solo las de esa carpeta, sin pasar por una sesión vacía',
      (t) async {
        final api = await abrir(t);
        await t.tap(find.byKey(const Key('campo-cuenta')));
        await t.pumpAndSettle();
        await t.tap(find.text('Work · por defecto · Max'));
        await t.runAsync(
          () => Future<void>.delayed(const Duration(milliseconds: 50)),
        );
        await t.pumpAndSettle();
        // Sin carpeta elegida no hay nada que avisar.
        expect(find.byKey(const Key('carpeta-con-chats')), findsNothing);
        await t.tap(find.text('proy'));
        await t.runAsync(
          () => Future<void>.delayed(const Duration(milliseconds: 50)),
        );
        await t.pumpAndSettle();
        expect(find.text(T.carpetaConChats(1)), findsOneWidget);
        expect(api.pedidos, contains('/api/m/chats?cwd=%2Fhome%2Fx%2Fproy'));

        await t.tap(find.byKey(const Key('retomar-de-carpeta')));
        await t.runAsync(
          () => Future<void>.delayed(const Duration(milliseconds: 50)),
        );
        await t.pumpAndSettle();
        // La lista ya viene recortada a la carpeta: no aparecen las de otras.
        expect(find.text('Arreglar el login'), findsOneWidget);
        expect(find.text('Idea del informe'), findsNothing);

        await t.tap(find.text('Arreglar el login'));
        await t.runAsync(
          () => Future<void>.delayed(const Duration(milliseconds: 50)),
        );
        await t.pumpAndSettle();
        final post = api.enviados.single;
        expect(post, contains('resume: c1'));
        expect(post, contains('cwd: /home/x/proy'));
        expect(post, contains('profile: work'));
      },
    );

    testWidgets('una carpeta que no es un repo no ofrece el worktree', (t) async {
      await abrir(t);
      await completar(t);
      expect(find.byKey(const Key('worktree-nuevo')), findsNothing);
    });

    testWidgets(
      'en un repo ofrece el worktree: exige nombre y lo manda al crear',
      (t) async {
        final api = await abrir(t, repo: true);
        await completar(t);
        await t.runAsync(
          () => Future<void>.delayed(const Duration(milliseconds: 50)),
        );
        await t.pumpAndSettle();
        expect(find.byKey(const Key('worktree-nuevo')), findsOneWidget);
        await t.ensureVisible(find.byKey(const Key('worktree-nuevo')));
        await t.tap(find.byKey(const Key('worktree-nuevo')));
        await t.pumpAndSettle();
        // Sin nombre no se puede abrir: de ahí salen la carpeta y la rama.
        expect(find.text(T.nombreAyudaWorktree), findsOneWidget);
        final boton = find.widgetWithText(FilledButton, T.abrirSesion);
        await t.ensureVisible(boton);
        expect(t.widget<FilledButton>(boton).onPressed, isNull);
        await t.enterText(find.widgetWithText(TextField, ''), 'bugs');
        await t.pump();
        expect(t.widget<FilledButton>(boton).onPressed, isNotNull);
        await crear(t);
        final post = api.enviados.single;
        expect(post, contains('POST /api/sessions'));
        expect(post, contains('worktree: true'));
        expect(post, contains('name: bugs'));
      },
    );

    testWidgets('sin activar el interruptor no manda worktree', (t) async {
      final api = await abrir(t, repo: true);
      await completar(t);
      await t.runAsync(
        () => Future<void>.delayed(const Duration(milliseconds: 50)),
      );
      await t.pumpAndSettle();
      await crear(t);
      expect(api.enviados.single, isNot(contains('worktree')));
    });

    testWidgets('sin tocar nada no manda modelo, pensamiento ni arranque', (
      t,
    ) async {
      final api = await abrir(t);
      await completar(t);
      await crear(t);
      final post = api.enviados.single;
      expect(post, isNot(contains('model')));
      expect(post, isNot(contains('effort')));
      expect(post, isNot(contains('runtime')));
      expect(post, isNot(contains('name')));
    });

    testWidgets(
      'un modelo sin niveles de pensamiento no ofrece la barra y descarta el nivel elegido',
      (t) async {
        final api = await abrir(t);
        await completar(t);
        await t.tap(find.byKey(const Key('pensamiento-defecto')));
        await t.pump();
        t.widget<Slider>(find.byKey(const Key('pensamiento'))).onChanged!(1);
        await t.pump();
        await t.tap(find.byKey(const Key('campo-modelo')));
        await t.pumpAndSettle();
        await t.tap(find.text('Haiku'));
        await t.pumpAndSettle();
        expect(find.byKey(const Key('pensamiento')), findsNothing);
        await crear(t);
        expect(api.enviados.single, isNot(contains('effort')));
        expect(api.enviados.single, contains('model: haiku'));
      },
    );

    testWidgets(
      'una terminal no manda modelo, pensamiento, arranque ni pantalla completa y oculta esas opciones',
      (t) async {
        final api = await abrir(t);
        await t.tap(find.text(T.tipoShell));
        await t.pump();
        await completar(t);
        expect(find.text(T.modelo), findsNothing);
        expect(find.text(T.pensamiento), findsNothing);
        expect(find.text(T.arranque), findsNothing);
        expect(find.text(T.pantallaCompleta), findsNothing);
        await crear(t);
        final post = api.enviados.single;
        expect(post, contains('kind: shell'));
        expect(post, isNot(contains('model')));
        expect(post, isNot(contains('runtime')));
      },
    );

    testWidgets(
      'cambiar de cuenta vuelve a pedir los modelos y la carpeta reciente se elige con un toque',
      (t) async {
        final api = await abrir(t);
        await completar(t);
        await t.tap(find.text('otro'));
        await t.pump();
        expect(find.text('…/x/otro'), findsOneWidget);
        await t.tap(find.byKey(const Key('campo-cuenta')));
        await t.pumpAndSettle();
        await t.tap(find.text('Personal · Pro'));
        await t.runAsync(
          () => Future<void>.delayed(const Duration(milliseconds: 50)),
        );
        await t.pumpAndSettle();
        expect(api.pedidos, contains('/api/profiles/personal/models'));
        // Los modelos y el correo son los de la cuenta nueva.
        expect(find.text('Por defecto (hoy: Haiku)'), findsOneWidget);
        expect(find.text('otro@mail.com · Acme'), findsOneWidget);
        await crear(t);
        expect(api.enviados.single, contains('profile: personal'));
        expect(api.enviados.single, contains('cwd: /home/x/otro'));
      },
    );

    testWidgets(
      'si el servidor rechaza, muestra su mensaje y deja reintentar',
      (t) async {
        await abrir(t, falla: true);
        await completar(t);
        await t.runAsync(() async {
          await t.tap(find.text(T.abrirSesion));
          await Future<void>.delayed(const Duration(milliseconds: 50));
        });
        await t.pump();
        expect(find.text('la carpeta no existe'), findsOneWidget);
        expect(find.text(T.abrirSesion), findsOneWidget);
      },
    );

    testWidgets('volver con datos cargados pregunta; sin datos sale directo', (
      t,
    ) async {
      t.view
        ..physicalSize = const Size(800, 2600)
        ..devicePixelRatio = 1;
      addTearDown(t.view.reset);
      final api = _ApiPc();
      final c = Controlador(api);
      await t.runAsync(c.refrescar);
      await t.pumpWidget(
        _envolver(
          Builder(
            builder: (context) => TextButton(
              onPressed: () => Navigator.of(context).push(
                MaterialPageRoute<void>(
                  builder: (_) => NuevaSesion(api: api, controlador: c),
                ),
              ),
              child: const Text('ir'),
            ),
          ),
        ),
      );
      await t.tap(find.text('ir'));
      await t.pumpAndSettle();
      // Sin nada cargado, volver no pregunta.
      await t.tap(find.byTooltip(T.volver));
      await t.pumpAndSettle();
      expect(find.text('ir'), findsOneWidget);
      // Con algo elegido pregunta; «Seguir» no sale y descartar sí.
      await t.tap(find.text('ir'));
      await t.pumpAndSettle();
      await t.enterText(find.byType(TextField), 'algo');
      await t.tap(find.text(T.cancelar));
      await t.pumpAndSettle();
      expect(find.text(T.descartarSesionNueva), findsOneWidget);
      await t.tap(find.descendant(of: find.byType(AlertDialog), matching: find.text(T.cancelar)));
      await t.pumpAndSettle();
      expect(find.byType(NuevaSesion), findsOneWidget);
      await t.tap(find.byTooltip(T.volver));
      await t.pumpAndSettle();
      await t.tap(find.byKey(const Key('confirmar-accion')));
      await t.pumpAndSettle();
      expect(find.byType(NuevaSesion), findsNothing);
    });

    testWidgets(
      'el selector de carpetas entra a una subcarpeta y devuelve la elegida',
      (t) async {
        await abrir(t);
        await t.tap(find.byKey(const Key('campo-carpeta')));
        await t.runAsync(
          () => Future<void>.delayed(const Duration(milliseconds: 50)),
        );
        await t.pumpAndSettle();
        await t.tap(find.text('uno'));
        await t.runAsync(
          () => Future<void>.delayed(const Duration(milliseconds: 50)),
        );
        await t.pumpAndSettle();
        await t.tap(find.text(T.usarEstaCarpeta));
        await t.pumpAndSettle();
        expect(find.text('…/x/uno'), findsOneWidget);
      },
    );
  });
}
