import 'package:claude_manager_v3/api.dart';
import 'package:claude_manager_v3/controlador.dart';
import 'package:claude_manager_v3/enlaces.dart';
import 'package:claude_manager_v3/jira_foco.dart';
import 'package:claude_manager_v3/main.dart' show Shell;
import 'package:claude_manager_v3/seguridad.dart';
import 'package:claude_manager_v3/modelos.dart';
import 'package:claude_manager_v3/screens/atencion.dart';
import 'package:claude_manager_v3/screens/tarjetas.dart';
import 'package:claude_manager_v3/textos.dart';
import 'package:claude_manager_v3/theme.dart';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';

class _Api extends Api {
  final enviados = <String>[];
  var visto = false;

  @override
  Future<dynamic> enviar(String metodo, String ruta, [Object? cuerpo]) async {
    enviados.add('$metodo $ruta $cuerpo');
    if (ruta == '/api/m/jira/seen') visto = true;
    return null;
  }

  @override
  Future<dynamic> obtener(String ruta) async {
    switch (ruta) {
      case '/api/permissions':
        return [];
      case '/api/m/jira/issue?account=a1&key=PROY-707':
        return {
          'key': 'PROY-707',
          'description': 'Al revocar se ve un error genérico.',
          'assignee': 'Ana',
          'labels': ['backend', 'ux'],
        };
      case '/api/m/jira/issue?account=a1&key=PROY-700':
        return {
          'key': 'PROY-700',
          'description': 'El ranking no ordena por monto.',
          'assignee': 'Ana',
          'labels': [],
        };
      case '/api/m/jira/cards':
        return [
          {
            'account': 'a1',
            'name': 'Acme',
            'color': '#7aa2f7',
            'fetchedAt': 1,
            'issues': [
              {
                'key': 'PROY-707',
                'summary': 'Mensaje claro al revocar',
                'status': 'Por hacer',
                'category': 'todo',
                'priority': 'Alta',
                'projectName': 'Sitio web',
                'url': 'https://x.atlassian.net/browse/PROY-707',
              },
              {
                'key': 'PROY-700',
                'summary': 'Gráfico de ranking',
                'status': 'En QA',
                'category': 'doing',
                'url': 'https://x.atlassian.net/browse/PROY-700',
              },
            ],
          },
        ];
      case '/api/m/jira/events':
        return {
          'events': [
            {
              'id': 'e1',
              'account': 'a1',
              'accountName': 'Acme',
              'kind': 'status',
              'key': 'PROY-700',
              'summary': 'Gráfico de ranking',
              'from': 'En desarrollo',
              'to': 'En QA',
              'url': 'https://x.atlassian.net/browse/PROY-700',
              'seen': visto,
            },
          ],
        };
    }
    return {'sessions': []};
  }
}

class _Huella implements Huella {
  @override
  Future<bool> disponible() async => true;
  @override
  Future<bool> pedir(String motivo) async => true;
}

class _ApiSinDetalle extends _Api {
  @override
  Future<dynamic> obtener(String ruta) async {
    if (ruta.startsWith('/api/m/jira/issue')) throw ApiError(502, 'sin Jira');
    return super.obtener(ruta);
  }
}

Future<Controlador> _con(_Api api) async {
  final c = Controlador(api)
    ..estado = Estado(boot: 'b', workspaces: const [], sesiones: const [])
    ..conectada = true;
  await c.refrescar();
  return c;
}

void main() {
  test('la tarjeta lee el último cambio de estado que manda la PC', () {
    final t = TarjetaJira.desde({
      'key': 'WEB-1',
      'summary': 'x',
      'status': 'En pruebas',
      'category': 'doing',
      'statusChanged': 1762000000000,
    });
    expect(t.cambioEstado, 1762000000000);
    expect(TarjetaJira.desde({'key': 'WEB-2'}).cambioEstado, 0);
  });

  test(
    'el controlador lee tarjetas y avisos, sin token ni escritura',
    () async {
      final api = _Api();
      final c = await _con(api);
      expect(c.tableros.single.nombre, 'Acme');
      expect(c.tableros.single.tarjetas.length, 2);
      expect(
        c.avisosJira.single.texto,
        'PROY-700 pasó de «En desarrollo» a «En QA»',
      );
      expect(c.avisosJiraSinVer, 1);
      expect(api.enviados, isEmpty);
    },
  );

  test(
    'marcar vistas llama a la ruta de solo lectura y baja el contador',
    () async {
      final api = _Api();
      final c = await _con(api);
      await c.marcarJiraVistos();
      expect(api.enviados.single, startsWith('POST /api/m/jira/seen'));
      expect(c.avisosJiraSinVer, 0);
    },
  );

  testWidgets('tocar una novedad de Jira abre el contenido de la tarjeta', (
    t,
  ) async {
    final c = await _con(_Api());
    await t.pumpWidget(
      MaterialApp(
        theme: buildTheme(),
        home: Scaffold(body: Atencion(controlador: c)),
      ),
    );
    await t.tap(find.text('PROY-700 pasó de «En desarrollo» a «En QA»'));
    await t.pumpAndSettle();
    expect(find.text('El ranking no ordena por monto.'), findsOneWidget);
    expect(
      find.textContaining('En QA'),
      findsWidgets,
    ); // el estado nuevo, en la hoja
    expect(
      find.text(T.jiraAbrir),
      findsOneWidget,
    ); // el enlace a Jira queda como botón
    expect(find.byKey(const Key('tarjeta-copiar')), findsOneWidget);
  });

  testWidgets('Atención muestra las novedades de Jira y Tarjetas las agrupa', (
    t,
  ) async {
    final c = await _con(_Api());
    await t.pumpWidget(
      MaterialApp(
        theme: buildTheme(),
        home: Scaffold(body: Atencion(controlador: c)),
      ),
    );
    expect(find.text(T.novedadesJira), findsOneWidget);
    expect(
      find.text('PROY-700 pasó de «En desarrollo» a «En QA»'),
      findsOneWidget,
    );

    await t.pumpWidget(
      MaterialApp(
        theme: buildTheme(),
        home: Scaffold(body: Tarjetas(controlador: c)),
      ),
    );
    expect(find.text('Acme'), findsOneWidget);
    // «En QA» es una prueba: no es «Trabajando», es «Para probar». «Por hacer» arranca cerrada.
    expect(find.text(T.jiraProbar), findsOneWidget);
    expect(
      find.text(T.jiraPrioridad),
      findsOneWidget,
    ); // PROY-707 es Alta y no está empezada
    await t.tap(find.text('Mensaje claro al revocar'));
    await t.pumpAndSettle();
    expect(find.text(T.jiraAbrir), findsOneWidget);
    expect(
      find.textContaining('Sitio web'),
      findsWidgets,
    ); // el proyecto, en la hoja de detalle
    expect(esEnlaceSeguro('https://x.atlassian.net/browse/PROY-707'), isTrue);
  });

  testWidgets(
    'el detalle ofrece abrir una sesión solo si la pantalla lo permite',
    (t) async {
      final c = await _con(_Api());
      Future<void> tocar() async {
        await t.tap(find.text('Mensaje claro al revocar'));
        await t.pumpAndSettle();
      }

      await t.pumpWidget(
        MaterialApp(
          theme: buildTheme(),
          home: Scaffold(body: Tarjetas(controlador: c)),
        ),
      );
      await tocar();
      expect(find.byKey(const Key('tarjeta-abrir-sesion')), findsNothing);
      await t.tapAt(const Offset(5, 5)); // cierra la hoja
      await t.pumpAndSettle();

      String? cuenta;
      String? clave;
      await t.pumpWidget(
        MaterialApp(
          theme: buildTheme(),
          home: Scaffold(
            body: Tarjetas(
              controlador: c,
              alAbrirSesion: (a, x) {
                cuenta = a;
                clave = x.clave;
              },
            ),
          ),
        ),
      );
      await tocar();
      await t.tap(find.byKey(const Key('tarjeta-abrir-sesion')));
      await t.pumpAndSettle();
      expect((cuenta, clave), ('a1', 'PROY-707'));
    },
  );

  testWidgets('el detalle trae y muestra el contenido de la tarjeta', (
    t,
  ) async {
    final c = await _con(_Api());
    await t.pumpWidget(
      MaterialApp(
        theme: buildTheme(),
        home: Scaffold(
          body: Tarjetas(controlador: c, api: _Api()),
        ),
      ),
    );
    await t.tap(find.text('Mensaje claro al revocar'));
    await t.pumpAndSettle();
    expect(find.text('Al revocar se ve un error genérico.'), findsOneWidget);
    expect(find.textContaining('Ana'), findsOneWidget);
    expect(find.textContaining('backend, ux'), findsOneWidget);
    // Solo se lee: la hoja no ofrece cambiar estado ni reasignar.
    expect(find.byType(FilledButton), findsNothing);
    expect(find.byType(OutlinedButton), findsOneWidget); // solo «Abrir»
  });

  // Regresión: el Shell no le pasaba `api` a Tarjetas y el detalle quedaba sin pedir el contenido, sin error a la vista.
  testWidgets(
    'en la app completa, el detalle de una tarjeta muestra su contenido',
    (t) async {
      t.view
        ..physicalSize = const Size(800, 2000)
        ..devicePixelRatio = 1;
      addTearDown(t.view.reset);
      final api = _Api();
      final c = await _con(api);
      await t.pumpWidget(
        MaterialApp(
          theme: buildTheme(),
          home: Shell(
            api: api,
            controlador: c,
            seguridad: Seguridad(huella: _Huella()),
          ),
        ),
      );
      await t.tap(find.text(T.tabTarjetas).last);
      await t.pumpAndSettle();
      await t.tap(find.text('Mensaje claro al revocar'));
      await t.pumpAndSettle();
      expect(find.text('Al revocar se ve un error genérico.'), findsOneWidget);
      expect(find.byKey(const Key('tarjeta-abrir-sesion')), findsOneWidget);
    },
  );

  testWidgets('si no se puede traer el contenido, ofrece reintentar', (
    t,
  ) async {
    final c = await _con(_Api());
    await t.pumpWidget(
      MaterialApp(
        theme: buildTheme(),
        home: Scaffold(
          body: Tarjetas(controlador: c, api: _ApiSinDetalle()),
        ),
      ),
    );
    await t.tap(find.text('Mensaje claro al revocar'));
    await t.pumpAndSettle();
    expect(find.text(T.jiraDetalleFallo), findsOneWidget);
    expect(find.text(T.reintentar), findsOneWidget);
  });

  testWidgets('sin cuentas de Jira explica que se conectan desde la PC', (
    t,
  ) async {
    final c = Controlador(Api())..conectada = true;
    await t.pumpWidget(
      MaterialApp(
        theme: buildTheme(),
        home: Scaffold(body: Tarjetas(controlador: c)),
      ),
    );
    expect(find.text(T.jiraVacio), findsOneWidget);
  });

  group('ordenar por foco', () {
    TarjetaJira t(
      String k,
      String estado,
      String cat,
      String prio, {
      int act = 0,
      String titulo = 'x',
    }) => TarjetaJira(
      clave: k,
      titulo: titulo,
      estado: estado,
      categoria: cat,
      prioridad: prio,
      tipo: '',
      proyecto: 'IA',
      url: '',
      actualizada: act,
    );

    test('cada tarjeta cae en una sola sección', () {
      final g = agruparFoco([
        t('A', 'En curso', 'doing', 'Medium'),
        t('B', 'Pruebas', 'doing', 'Highest'),
        t('C', 'Pruebas', 'doing', 'Medium'),
        t('D', 'Tareas por hacer', 'todo', 'High'),
        t('E', 'Tareas por hacer', 'todo', 'Low'),
        t('F', 'Finalizada', 'done', 'High'),
      ]);
      expect(g[SeccionFoco.trabajando]!.map((x) => x.clave), ['A']);
      expect(g[SeccionFoco.prioridad]!.map((x) => x.clave), ['B', 'D']);
      expect(g[SeccionFoco.probar]!.map((x) => x.clave), ['C']);
      expect(g[SeccionFoco.porHacer]!.map((x) => x.clave), ['E']);
      expect(g[SeccionFoco.hecho]!.map((x) => x.clave), ['F']);
    });

    test('prioridad máxima antes que alta, y las que más esperan primero', () {
      final g = agruparFoco([
        t('nueva', 'Pruebas', 'doing', 'Highest', act: 900),
        t('vieja', 'Pruebas', 'doing', 'Highest', act: 100),
        t('alta', 'Pruebas', 'doing', 'High', act: 50),
      ]);
      expect(g[SeccionFoco.prioridad]!.map((x) => x.clave), [
        'vieja',
        'nueva',
        'alta',
      ]);
    });

    test('entiende la prioridad en español', () {
      expect(prioridadJira(t('x', '', 'todo', 'Más alta')), 0);
      expect(prioridadJira(t('x', '', 'todo', 'Alta')), 1);
      expect(prioridadJira(t('x', '', 'todo', 'Baja')), 3);
      expect(prioridadJira(t('x', '', 'todo', '')), 2);
    });

    test('módulos desde el prefijo del título; los sueltos van a «otros»', () {
      final m = porModulo([
        t('1', '', 'todo', 'Medium', titulo: 'CLI-04 · uno'),
        t('2', '', 'todo', 'Medium', titulo: 'CLI · dos'),
        t('3', '', 'todo', 'Medium', titulo: 'PRV-01 · solo'),
        t('4', '', 'todo', 'Medium', titulo: 'Sin prefijo alguno'),
        t('5', '', 'todo', 'Medium', titulo: 'CIR-01 · a'),
        t('6', '', 'todo', 'Medium', titulo: 'CIR-02 · b'),
        t('7', '', 'todo', 'Medium', titulo: 'CIR-03 · c'),
      ]);
      expect(m.map((e) => '${e.key}:${e.value.length}'), [
        'CIR:3',
        'CLI:2',
        'otros:2',
      ]);
    });
  });
}
