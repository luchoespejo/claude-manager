import 'package:claude_manager_v3/api.dart';
import 'package:claude_manager_v3/controlador.dart';
import 'package:claude_manager_v3/enlaces.dart';
import 'package:claude_manager_v3/screens/ajustes.dart';
import 'package:claude_manager_v3/screens/atencion.dart';
import 'package:claude_manager_v3/seguridad.dart';
import 'package:claude_manager_v3/theme.dart';
import 'package:claude_manager_v3/version.dart';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:shared_preferences/shared_preferences.dart';

class _ApiPc extends Api {
  _ApiPc(this.version) {
    base = 'http://x:1';
    cookie = 'c=1';
  }

  final Object? version;
  final pedidos = <String>[];

  @override
  Future<dynamic> obtener(String ruta) async {
    pedidos.add(ruta);
    return switch (ruta) {
      '/api/version' => version,
      Api.rutaEstado => {'boot': 'b', 'workspaces': [], 'sessions': []},
      '/api/usage' => <String, dynamic>{},
      _ => [],
    };
  }
}

void main() {
  setUp(() => SharedPreferences.setMockInitialValues({}));

  test('compara por número, no por texto', () {
    expect(versionMasNueva('v0.10.0', 'v0.9.3'), isTrue);
    expect(versionMasNueva('v0.5.0', 'v0.5.0-beta.1'), isTrue);
    expect(versionMasNueva('v0.4.1', 'v0.4.1'), isFalse);
    expect(versionMasNueva('v0.4.0', 'v0.4.1'), isFalse);
    expect(versionMasNueva('v0.5.0', ''), isFalse);
    expect(versionMasNueva('cualquiera', 'v0.4.1'), isFalse);
  });

  Future<Controlador> con(Object? respuesta, {String esta = 'v0.4.1'}) async {
    final c = Controlador(_ApiPc(respuesta), version: esta);
    await c.refrescar();
    return c;
  }

  test('avisa si hay otra, y no con un servidor de antes', () async {
    expect(
      (await con({'build': 'x', 'latest': 'v0.5.0'})).versionNueva,
      'v0.5.0',
    );
    expect(
      (await con({'build': 'x', 'latest': 'v0.4.1'})).versionNueva,
      isNull,
    );
    final viejo = await con({'build': 'x'});
    expect(viejo.versionNueva, isNull);
    expect(viejo.conectada, isTrue);
  });

  test('compilada a mano no pregunta', () async {
    final api = _ApiPc({'latest': 'v9.0.0'});
    await Controlador(api, version: '').refrescar();
    expect(api.pedidos, isNot(contains('/api/version')));
  });

  testWidgets('la fila de Ajustes abre siempre la página de descargas', (
    t,
  ) async {
    final antes = abrirEnNavegador;
    addTearDown(() => abrirEnNavegador = antes);
    Uri? abierta;
    abrirEnNavegador = (u) async {
      abierta = u;
      return true;
    };
    final c = await con({'latest': 'v0.5.0'});
    await t.pumpWidget(
      MaterialApp(
        theme: buildTheme(),
        home: Ajustes(
          controlador: c,
          seguridad: Seguridad(),
          alDesvincular: () {},
        ),
      ),
    );
    await t.tap(find.byKey(const Key('version-nueva')));
    expect(abierta.toString(), paginaDescargas);
    await t.pumpWidget(
      MaterialApp(
        theme: buildTheme(),
        home: Scaffold(
          body: Atencion(controlador: c, alAjustes: () {}),
        ),
      ),
    );
    expect(t.widget<Badge>(find.byType(Badge)).isLabelVisible, isTrue);
  });
}
