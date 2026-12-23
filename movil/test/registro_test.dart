import 'package:claude_manager_v3/api.dart';
import 'package:claude_manager_v3/controlador.dart';
import 'package:claude_manager_v3/modelos.dart';
import 'package:claude_manager_v3/registro.dart';
import 'package:claude_manager_v3/screens/ajustes.dart';
import 'package:claude_manager_v3/screens/atencion.dart';
import 'package:claude_manager_v3/seguridad.dart';
import 'package:claude_manager_v3/textos.dart';
import 'package:claude_manager_v3/theme.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:shared_preferences/shared_preferences.dart';

class _Huella implements Huella {
  @override
  Future<bool> disponible() async => true;
  @override
  Future<bool> pedir(String motivo) async => true;
}

class _Quieto extends Controlador {
  _Quieto(super.api) {
    estado = Estado(boot: 'b', workspaces: [], sesiones: []);
  }
  @override
  Future<void> iniciar() async {}
}

class _Api extends Api {
  _Api() {
    base = 'https://pc.ts.net';
    cookie = 'cpm_s=x';
  }
}

class _ApiRota extends Api {
  _ApiRota() {
    base = 'https://pc.ts.net';
    cookie = 'cpm_s=x';
  }

  @override
  Future<dynamic> obtener(String ruta) async => throw ApiError(500, 'caído');
}

void main() {
  setUp(() {
    SharedPreferences.setMockInitialValues({});
    Registro.instancia.borrar();
  });

  group('Registro', () {
    test('anota con hora, tapa la clave y se queda con las últimas líneas', () {
      final r = Registro.instancia;
      r.anotar(
        'falló https://pc/login?k=SECRETA y siguió',
        ahora: DateTime(2026, 1, 1, 9, 5, 7),
      );
      expect(r.lineas.single, '09:05:07 falló https://pc/login?k=… y siguió');
      expect(r.texto, isNot(contains('SECRETA')));
      for (var i = 0; i < Registro.maximo + 20; i++) {
        r.anotar('línea $i');
      }
      expect(r.lineas.length, Registro.maximo);
      expect(r.lineas.last, endsWith('línea ${Registro.maximo + 19}'));
    });

    test('desvincular queda anotado', () async {
      await _Api().desvincular();
      expect(Registro.instancia.texto, contains('Desvinculado'));
    });

    test('un corte repetido de conexión deja una sola línea', () async {
      final c = Controlador(_ApiRota());
      await c.refrescar();
      await c.refrescar();
      await c.refrescar();
      final lineas = Registro.instancia.lineas.where(
        (l) => l.contains('Conexión:'),
      );
      expect(lineas, hasLength(1));
    });
  });

  group('Ajustes: registro', () {
    testWidgets('muestra lo anotado y «Copiar» lo manda al portapapeles', (
      t,
    ) async {
      // Pantalla alta: la sección de Dictado empuja el Registro más abajo.
      t.view
        ..physicalSize = const Size(800, 2600)
        ..devicePixelRatio = 1;
      addTearDown(t.view.reset);
      Registro.instancia.anotar('Vincular falló: HttpException: cortada');
      String? copiado;
      t.binding.defaultBinaryMessenger.setMockMethodCallHandler(
        SystemChannels.platform,
        (call) async {
          if (call.method == 'Clipboard.setData') {
            copiado = (call.arguments as Map)['text'] as String;
          }
          return null;
        },
      );
      final c = _Quieto(_Api());
      await t.pumpWidget(
        MaterialApp(
          theme: buildTheme(),
          home: Ajustes(
            controlador: c,
            alDesvincular: () {},
            seguridad: Seguridad(huella: _Huella()),
          ),
        ),
      );
      await t.scrollUntilVisible(
        find.text(T.copiar),
        300,
        scrollable: find.byType(Scrollable).first,
      );
      expect(find.textContaining('HttpException: cortada'), findsOneWidget);
      await t.tap(find.text(T.copiar));
      await t.pump();
      expect(copiado, contains('HttpException: cortada'));
      expect(find.text(T.registroCopiado), findsOneWidget);
      await t.tap(find.text(T.borrarRegistro));
      await t.pumpAndSettle();
      // Pide confirmar: cancelar lo deja como está.
      await t.tap(find.text(T.cancelar));
      await t.pumpAndSettle();
      expect(find.text(T.registroVacio), findsNothing);
      await t.tap(find.text(T.borrarRegistro));
      await t.pumpAndSettle();
      await t.tap(find.byKey(const Key('confirmar-accion')));
      await t.pumpAndSettle();
      expect(find.text(T.registroVacio), findsOneWidget);
    });
  });

  group('Atención: acceso a Ajustes', () {
    testWidgets(
      'el engranaje del encabezado abre Ajustes, donde se desvincula',
      (t) async {
        var abierto = false;
        final c = _Quieto(_Api());
        await t.pumpWidget(
          MaterialApp(
            theme: buildTheme(),
            home: Scaffold(
              body: Atencion(controlador: c, alAjustes: () => abierto = true),
            ),
          ),
        );
        await t.tap(find.byTooltip(T.ajustes));
        expect(abierto, isTrue);
      },
    );
  });
}
