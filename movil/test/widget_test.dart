import 'dart:io';

import 'package:claude_manager_v3/api.dart';
import 'package:claude_manager_v3/controlador.dart';
import 'package:claude_manager_v3/modelos.dart';
import 'package:claude_manager_v3/main.dart';
import 'package:claude_manager_v3/screens/escaner.dart';
import 'package:claude_manager_v3/textos.dart';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:shared_preferences/shared_preferences.dart';

/// Api que no sale a la red: guarda lo que se le pidió y responde lo que cada prueba necesita.
class _ApiFalsa extends Api {
  _ApiFalsa({this.falla, this.rompe});

  final ApiError? falla;

  /// Un error que no es de los previstos (conexión cortada a medias, etc.).
  final Object? rompe;
  final List<(String, String)> vinculaciones = [];

  @override
  Future<void> vincular(String direccion, String clave) async {
    vinculaciones.add((direccion, clave));
    if (falla != null) throw falla!;
    if (rompe != null) throw rompe!;
    base = 'https://pc.ts.net';
    cookie = 'cpm_s=X';
  }
}

/// Controlador que no sale a la red: en estas pruebas solo importa qué pantalla se muestra.
class _Quieto extends Controlador {
  // Con el estado ya cargado, la pantalla de Atención no queda girando y pumpAndSettle termina.
  _Quieto(super.api) {
    estado = Estado(boot: 'b', workspaces: [], sesiones: []);
  }

  @override
  Future<void> iniciar() async {}
}

void main() {
  setUp(() => SharedPreferences.setMockInitialValues({}));

  Future<void> abrir(
    WidgetTester t,
    Api api, {
    Future<String?> Function(BuildContext)? escanear,
  }) async {
    await t.pumpWidget(App(api: api, fabrica: _Quieto.new, escanear: escanear));
    await t.pumpAndSettle();
  }

  group('sin vincular', () {
    testWidgets('abre en la conexión y no en las pestañas', (t) async {
      await abrir(t, _ApiFalsa());
      expect(find.text(T.conectarTitulo), findsOneWidget);
      expect(find.text(T.tabCodigo), findsNothing);
    });

    testWidgets(
      'un error imprevisto de red se muestra y no deja el botón mudo',
      (t) async {
        final api = _ApiFalsa(rompe: const HttpException('cortada'));
        await abrir(t, api);
        await t.enterText(
          find.byType(TextField),
          'https://pc.ts.net/login?k=X',
        );
        await t.tap(find.text(T.conectar));
        await t.pumpAndSettle();
        expect(find.textContaining('No se pudo vincular'), findsOneWidget);
        expect(find.textContaining('HttpException'), findsOneWidget);
        expect(
          find.text(T.conectar),
          findsOneWidget,
        ); // el botón vuelve a andar
      },
    );

    testWidgets(
      'si el celular no puede guardar el vínculo, igual entra y avisa',
      (t) async {
        final api = _ApiFalsa()..errorAlGuardar = 'PlatformException: boom';
        await abrir(t, api);
        await t.enterText(
          find.byType(TextField),
          'https://pc.ts.net/login?k=X',
        );
        await t.tap(find.text(T.conectar));
        await t.pumpAndSettle();
        expect(find.textContaining('no pudo guardarlo'), findsOneWidget);
        expect(find.text(T.tabCodigo), findsWidgets);
      },
    );

    testWidgets('el motivo de un error imprevisto no filtra la clave', (
      t,
    ) async {
      final api = _ApiFalsa(
        rompe: const HttpException('falló https://pc/login?k=SECRETA'),
      );
      await abrir(t, api);
      await t.enterText(
        find.byType(TextField),
        'https://pc.ts.net/login?k=SECRETA',
      );
      await t.tap(find.text(T.conectar));
      await t.pumpAndSettle();
      final error = t.widget<Text>(find.byKey(const Key('error'))).data!;
      expect(error, isNot(contains('SECRETA')));
      expect(error, contains('k=…'));
    });

    testWidgets(
      'hay una sola caja de texto: el enlace trae dirección y clave',
      (t) async {
        await abrir(t, _ApiFalsa());
        expect(find.byType(TextField), findsOneWidget);
        expect(find.text(T.enlace), findsOneWidget);
        expect(find.text('Clave'), findsNothing);
        expect(find.text(T.escanearQr), findsOneWidget);
      },
    );

    testWidgets('sin dirección avisa y no llama al servidor', (t) async {
      final api = _ApiFalsa();
      await abrir(t, api);
      await t.tap(find.text(T.conectar));
      await t.pump();
      expect(find.text(T.faltaDireccion), findsOneWidget);
      expect(api.vinculaciones, isEmpty);
    });

    testWidgets('un enlace sin la clave avisa y no llama al servidor', (
      t,
    ) async {
      final api = _ApiFalsa();
      await abrir(t, api);
      await t.enterText(find.byType(TextField).first, 'pc.ts.net');
      await t.tap(find.text(T.conectar));
      await t.pump();
      expect(find.text(T.faltaClave), findsOneWidget);
      expect(api.vinculaciones, isEmpty);
    });

    testWidgets(
      'el enlace completo alcanza: manda la dirección tal cual y entra',
      (t) async {
        final api = _ApiFalsa();
        await abrir(t, api);
        await t.enterText(
          find.byType(TextField).first,
          'https://pc.ts.net/login?k=ABC',
        );
        await t.tap(find.text(T.conectar));
        await t.pumpAndSettle();
        expect(api.vinculaciones.single.$1, 'https://pc.ts.net/login?k=ABC');
        expect(find.text(T.tabCodigo), findsWidgets);
      },
    );

    testWidgets('escanear el QR vincula con el enlace, sin escribir nada', (
      t,
    ) async {
      final api = _ApiFalsa();
      await abrir(
        t,
        api,
        escanear: (_) async => 'https://pc.ts.net/login?k=QR',
      );
      await t.tap(find.text(T.escanearQr));
      await t.pumpAndSettle();
      expect(api.vinculaciones.single.$1, 'https://pc.ts.net/login?k=QR');
      expect(api.vinculaciones.single.$2, '');
      expect(find.text(T.tabCodigo), findsWidgets);
    });

    testWidgets('cancelar el escaneo no vincula nada', (t) async {
      final api = _ApiFalsa();
      await abrir(t, api, escanear: (_) async => null);
      await t.tap(find.text(T.escanearQr));
      await t.pumpAndSettle();
      expect(api.vinculaciones, isEmpty);
      expect(find.text(T.conectarTitulo), findsOneWidget);
    });

    test(
      'solo el enlace de entrada de la PC cuenta como QR de vinculación',
      () {
        expect(esEnlaceDeVinculacion('https://pc.ts.net/login?k=ABC'), isTrue);
        expect(
          esEnlaceDeVinculacion(' https://pc.ts.net:8790/login?k=ABC '),
          isTrue,
        );
        expect(
          esEnlaceDeVinculacion('https://pc.ts.net/login'),
          isFalse,
        ); // sin clave
        expect(esEnlaceDeVinculacion('https://pc.ts.net/otra?k=ABC'), isFalse);
        expect(esEnlaceDeVinculacion('WIFI:S:casa;T:WPA;P:x;;'), isFalse);
        expect(esEnlaceDeVinculacion('hola'), isFalse);
        expect(esEnlaceDeVinculacion(null), isFalse);
      },
    );

    testWidgets(
      'clave incorrecta: muestra el mensaje y se queda en la conexión',
      (t) async {
        await abrir(t, _ApiFalsa(falla: ApiError(401, 'Clave incorrecta')));
        await t.enterText(
          find.byType(TextField),
          'https://pc.ts.net/login?k=mala',
        );
        await t.tap(find.text(T.conectar));
        await t.pumpAndSettle();
        expect(find.text('Clave incorrecta'), findsOneWidget);
        expect(find.text(T.conectarTitulo), findsOneWidget);
      },
    );
  });

  group('ya vinculada', () {
    testWidgets('abre directo en las pestañas, sin pedir nada', (t) async {
      SharedPreferences.setMockInitialValues({
        'base': 'https://pc.ts.net',
        'cookie': 'cpm_s=X',
      });
      await abrir(t, Api());
      expect(find.text(T.conectarTitulo), findsNothing);
      expect(find.text(T.tabAtencion), findsWidgets);
    });

    testWidgets(
      'las pestañas existen y PRs abre la bandeja',
      (t) async {
        SharedPreferences.setMockInitialValues({
          'base': 'https://pc.ts.net',
          'cookie': 'cpm_s=X',
        });
        await abrir(t, Api());
        for (final nombre in [
          T.tabAtencion,
          T.tabCodigo,
          T.tabPrs,
          T.tabConsumo,
        ]) {
          expect(find.text(nombre), findsWidgets);
        }
        await t.tap(find.text(T.tabPrs).last);
        await t.pump();
        expect(find.text(T.prsTitulo), findsWidgets);
        expect(find.byKey(const Key('prs-filtro-revisar')), findsOneWidget);
      },
    );
  });
}
