import 'package:claude_manager_v3/api.dart';
import 'package:claude_manager_v3/controlador.dart';
import 'package:claude_manager_v3/main.dart';
import 'package:claude_manager_v3/modelos.dart';
import 'package:claude_manager_v3/preferencias.dart';
import 'package:claude_manager_v3/screens/ajustes.dart';
import 'package:claude_manager_v3/screens/bloqueo.dart';
import 'package:claude_manager_v3/seguridad.dart';
import 'package:claude_manager_v3/textos.dart';
import 'package:claude_manager_v3/theme.dart';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:shared_preferences/shared_preferences.dart';

class _Huella implements Huella {
  _Huella({this.hay = true, this.acepta = true});
  bool hay;
  bool acepta;
  int pedidos = 0;

  @override
  Future<bool> disponible() async => hay;

  @override
  Future<bool> pedir(String motivo) async {
    pedidos++;
    return acepta;
  }
}

class _ApiPc extends Api {
  _ApiPc() {
    base = 'http://x:1';
    cookie = 'c=1';
  }
  final enviados = <String>[];

  @override
  Future<dynamic> obtener(String ruta) async {
    if (ruta == '/api/permissions') return [];
    if (ruta == '/api/profiles' || ruta == '/api/usage') {
      return ruta == '/api/usage' ? {} : [];
    }
    return {'boot': 'b', 'workspaces': [], 'sessions': []};
  }

  @override
  Future<dynamic> enviar(String metodo, String ruta, [Object? cuerpo]) async {
    enviados.add('$metodo $ruta $cuerpo');
    return null;
  }
}

/// No sale a la red ni deja relojes andando.
class _Quieto extends Controlador {
  _Quieto(super.api);
  @override
  Future<void> iniciar() async {}
}

Permiso _perm() => Permiso.desde({
  'id': 'p1',
  'sid': 's',
  'tool': 'Bash',
  'input': {'command': 'ls'},
  'created': 1,
});

Widget _envolver(Widget w) => MaterialApp(theme: buildTheme(), home: w);

void main() {
  setUp(() => SharedPreferences.setMockInitialValues({}));

  group('aprobar con huella (Controlador)', () {
    test('con la huella activada, aprobar la pide; si no se identifica, no se manda nada', () async {
      final api = _ApiPc();
      final h = _Huella(acepta: false);
      final seg = Seguridad(
        huella: h,
        preferencias: Preferencias(huellaPermisos: true),
      );
      final c = Controlador(api)..confirmar = seg.puedeAprobar;
      await expectLater(c.decidir(_perm(), true), throwsA(isA<SinConfirmar>()));
      expect(h.pedidos, 1);
      expect(api.enviados, isEmpty);
      h.acepta = true;
      await c.decidir(_perm(), true);
      expect(api.enviados.single, contains('POST /api/permissions/p1'));
      expect(api.enviados.single, contains('allow'));
    });

    test('rechazar nunca pide huella', () async {
      final api = _ApiPc();
      final h = _Huella(acepta: false);
      final c = Controlador(api)
        ..confirmar = Seguridad(
          huella: h,
          preferencias: Preferencias(huellaPermisos: true),
        ).puedeAprobar;
      await c.decidir(_perm(), false);
      expect(h.pedidos, 0);
      expect(api.enviados.single, contains('deny'));
    });

    test('responder una pregunta también pide huella', () async {
      final api = _ApiPc();
      final h = _Huella(acepta: false);
      final c = Controlador(api)
        ..confirmar = Seguridad(
          huella: h,
          preferencias: Preferencias(huellaPermisos: true),
        ).puedeAprobar;
      await expectLater(
        c.responder(_perm(), {'¿?': 'sí'}),
        throwsA(isA<SinConfirmar>()),
      );
      expect(api.enviados, isEmpty);
    });

    test('con la huella desactivada no pide nada', () async {
      final api = _ApiPc();
      final h = _Huella(acepta: false);
      final c = Controlador(api)..confirmar = Seguridad(huella: h).puedeAprobar;
      await c.decidir(_perm(), true);
      expect(h.pedidos, 0);
      expect(api.enviados, hasLength(1));
    });
  });

  group('Bloqueo', () {
    testWidgets('desactivado deja pasar sin pedir la huella', (t) async {
      final h = _Huella();
      await t.pumpWidget(
        _envolver(
          Bloqueo(
            seguridad: Seguridad(huella: h),
            activo: () => false,
            child: const Text('contenido'),
          ),
        ),
      );
      expect(find.text('contenido'), findsOneWidget);
      expect(h.pedidos, 0);
    });

    testWidgets('activado: tapa, pide la huella y destapa al identificarse', (
      t,
    ) async {
      final h = _Huella();
      await t.pumpWidget(
        _envolver(
          Bloqueo(
            seguridad: Seguridad(huella: h),
            activo: () => true,
            child: const Text('contenido'),
          ),
        ),
      );
      await t.pump();
      expect(h.pedidos, 1);
      expect(find.text('contenido'), findsOneWidget);
    });

    testWidgets('si no se identifica, queda tapada y se puede reintentar', (
      t,
    ) async {
      final h = _Huella(acepta: false);
      await t.pumpWidget(
        _envolver(
          Bloqueo(
            seguridad: Seguridad(huella: h),
            activo: () => true,
            child: const Text('contenido'),
          ),
        ),
      );
      await t.pump();
      expect(find.text('contenido'), findsNothing);
      expect(find.text(T.bloqueada), findsOneWidget);
      h.acepta = true;
      await t.tap(find.text(T.desbloquear));
      await t.pump();
      expect(find.text('contenido'), findsOneWidget);
      expect(h.pedidos, 2);
    });

    testWidgets(
      'al volver de segundo plano vuelve a pedir solo si pasó la gracia',
      (t) async {
        final h = _Huella();
        await t.pumpWidget(
          _envolver(
            Bloqueo(
              seguridad: Seguridad(huella: h),
              activo: () => true,
              gracia: Duration.zero,
              child: const Text('contenido'),
            ),
          ),
        );
        await t.pump();
        expect(h.pedidos, 1);
        t.binding.handleAppLifecycleStateChanged(AppLifecycleState.paused);
        t.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
        await t.pump();
        expect(h.pedidos, 2);
      },
    );

    testWidgets('salir un instante a otra app no bloquea', (t) async {
      final h2 = _Huella();
      await t.pumpWidget(
        _envolver(
          Bloqueo(
            seguridad: Seguridad(huella: h2),
            activo: () => true,
            child: const Text('c2'),
          ),
        ),
      );
      await t.pump();
      t.binding.handleAppLifecycleStateChanged(AppLifecycleState.paused);
      t.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
      await t.pump();
      expect(h2.pedidos, 1);
      expect(find.text('c2'), findsOneWidget);
    });
  });

  group('Bloqueo de la app entera', () {
    Future<_Huella> abrir(WidgetTester t, {required bool acepta}) async {
      SharedPreferences.setMockInitialValues({
        'seg_bloquear': true,
        'base': 'http://x:1',
        'cookie': 'c=1',
      });
      final h = _Huella(acepta: acepta);
      await t.pumpWidget(
        App(
          api: _ApiPc(),
          fabrica: _Quieto.new,
          seguridad: Seguridad(huella: h),
        ),
      );
      await t.pumpAndSettle();
      return h;
    }

    Future<void> irseUnRato(WidgetTester t) async {
      for (final e in const [
        AppLifecycleState.inactive,
        AppLifecycleState.hidden,
        AppLifecycleState.paused,
        AppLifecycleState.hidden,
        AppLifecycleState.inactive,
        AppLifecycleState.resumed,
      ]) {
        t.binding.handleAppLifecycleStateChanged(e);
      }
      await t.pump();
      await t.pump();
    }

    testWidgets('al abrir no arma las pestañas hasta identificarse', (t) async {
      final h = await abrir(t, acepta: false);
      expect(h.pedidos, 1);
      expect(find.text(T.bloqueada), findsOneWidget);
      expect(find.byType(Shell, skipOffstage: false), findsNothing);
      h.acepta = true;
      await t.tap(find.text(T.desbloquear));
      await t.pump();
      await t.pump();
      expect(find.byType(Shell), findsOneWidget);
      await t.pumpWidget(const SizedBox());
    });

    testWidgets('tapa también la pantalla abierta encima, y vuelve a ella', (
      t,
    ) async {
      final h = _Huella();
      final nav = GlobalKey<NavigatorState>();
      await t.pumpWidget(
        MaterialApp(
          navigatorKey: nav,
          builder: (_, w) => Bloqueo(
            seguridad: Seguridad(huella: h),
            activo: () => true,
            gracia: Duration.zero,
            child: w!,
          ),
          home: const Text('inicio'),
        ),
      );
      await t.pump();
      nav.currentState!.push(
        MaterialPageRoute<void>(
          builder: (_) => const Scaffold(body: TextField()),
        ),
      );
      await t.pumpAndSettle();
      await t.enterText(find.byType(TextField), 'borrador');
      h.acepta = false;
      await irseUnRato(t);
      expect(find.byType(TextField), findsNothing);
      expect(find.text(T.bloqueada), findsOneWidget);
      expect(t.testTextInput.isVisible, isFalse);
      h.acepta = true;
      await t.tap(find.text(T.desbloquear));
      await t.pumpAndSettle();
      expect(find.text('borrador'), findsOneWidget);
    });
  });

  group('Ajustes: avisos y seguridad', () {
    Future<(Seguridad, _Huella)> abrir(
      WidgetTester t, {
      bool hay = true,
      bool acepta = true,
    }) async {
      // Pantalla alta: Ajustes tiene más secciones y los interruptores de seguridad quedaban fuera de la vista.
      t.view
        ..physicalSize = const Size(800, 2600)
        ..devicePixelRatio = 1;
      addTearDown(t.view.reset);
      final h = _Huella(hay: hay, acepta: acepta);
      final seg = Seguridad(huella: h);
      final c = Controlador(_ApiPc());
      await t.runAsync(c.refrescar);
      await t.pumpWidget(
        _envolver(
          Ajustes(controlador: c, alDesvincular: () {}, seguridad: seg),
        ),
      );
      return (seg, h);
    }

    testWidgets('cada interruptor cambia la preferencia y la guarda', (
      t,
    ) async {
      final (seg, _) = await abrir(t);
      await t.tap(find.text(T.avisoNoMolestar));
      await t.pump();
      await t.runAsync(
        () => Future<void>.delayed(const Duration(milliseconds: 20)),
      );
      expect(seg.preferencias.noMolestar, isTrue);
      await t.tap(find.text(T.avisoTerminoAjuste));
      await t.pump();
      expect(seg.preferencias.sesionTermino, isFalse);
      final guardado = await t.runAsync(
        () => Preferencias.cargar(recargar: true),
      );
      expect(guardado!.noMolestar, isTrue);
    });

    testWidgets(
      'activar la huella la verifica antes; si el celular no tiene, avisa y no activa',
      (t) async {
        final (seg, h) = await abrir(t, hay: false);
        await t.ensureVisible(find.text(T.huellaPermisos));
        await t.tap(find.text(T.huellaPermisos));
        await t.pump();
        expect(find.text(T.huellaNoDisponible), findsOneWidget);
        expect(seg.preferencias.huellaPermisos, isFalse);
        expect(h.pedidos, 0);
      },
    );

    testWidgets('si falla la verificación no se activa; si pasa, sí', (
      t,
    ) async {
      final (seg, h) = await abrir(t, acepta: false);
      await t.ensureVisible(find.text(T.bloquearAlAbrir));
      await t.tap(find.text(T.bloquearAlAbrir));
      await t.pump();
      expect(seg.preferencias.bloquearAlAbrir, isFalse);
      h.acepta = true;
      await t.tap(find.text(T.bloquearAlAbrir));
      await t.pump();
      expect(seg.preferencias.bloquearAlAbrir, isTrue);
    });
  });
}
