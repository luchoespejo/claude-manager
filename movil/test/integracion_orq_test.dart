import 'dart:io';

import 'package:claude_manager_v3/api.dart';
import 'package:claude_manager_v3/controlador.dart';
import 'package:claude_manager_v3/screens/orq_alta.dart';
import 'package:claude_manager_v3/theme.dart';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:shared_preferences/shared_preferences.dart';

/// Orquestadores contra un servidor de verdad: arma uno con la pantalla de alta, le ajusta los límites y lo borra. Solo corre
/// con una instancia de prueba (`CPM_BASE` y `CPM_TOKEN`); nunca apuntarla al servidor que se está usando.
void main() {
  final base = Platform.environment['CPM_BASE'] ?? '';
  final token = Platform.environment['CPM_TOKEN'] ?? '';
  final salto = (base.isEmpty || token.isEmpty) ? 'sin CPM_BASE y CPM_TOKEN' : null;

  setUp(() => SharedPreferences.setMockInitialValues({}));

  testWidgets('alta, límites y borrado de un orquestador contra el servidor', (t) async {
    HttpOverrides.global = null; // el banco de pruebas de widgets bloquea la red; acá se habla con una instancia real
    t.view.physicalSize = const Size(900, 2400);
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);
    final api = Api()..usarLocal(base, token);
    final c = Controlador(api);
    String? id;
    await t.runAsync(() async {
      await c.refrescar();
      final b = await c.bibliotecaOrq();
      expect(b.roles, isNotEmpty);
      expect(b.rolesPorDefecto, isNotEmpty);
    });
    await t.pumpWidget(MaterialApp(theme: buildTheme(), home: Navigator(onGenerateRoute: (_) => MaterialPageRoute<void>(
      builder: (ctx) => Scaffold(body: Center(child: FilledButton(
        onPressed: () async => id = await Navigator.of(ctx).push<String>(
          MaterialPageRoute<String>(builder: (_) => OrqAlta(api: api, controlador: c)),
        ),
        child: const Text('abrir'),
      ))),
    ))));
    await t.tap(find.text('abrir'));
    await t.runAsync(() => Future<void>.delayed(const Duration(seconds: 3)));
    await t.pumpAndSettle();
    await t.enterText(find.byKey(const Key('orq-nombre')), 'prueba-alta-movil');
    await t.runAsync(() => Future<void>.delayed(const Duration(seconds: 2))); // la carpeta base y los roles llegan por la red
    await t.pump();
    await t.tap(find.byKey(const Key('orq-siguiente')));
    await t.pumpAndSettle();
    await t.tap(find.byKey(const Key('orq-siguiente')));
    await t.pumpAndSettle();
    await t.tap(find.byKey(const Key('orq-siguiente')));
    // crear y refrescar son varios pedidos de red seguidos: se alterna esperar la red y dibujar hasta que la pantalla cierra
    for (var i = 0; i < 30 && id == null; i++) {
      await t.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 500)));
      await t.pump(const Duration(milliseconds: 400));
    }
    await t.pumpAndSettle();
    expect(find.byType(SnackBar), findsNothing, reason: 'el alta no debía fallar');
    expect(id, isNotNull, reason: 'el servidor debía crear la sesión');

    await t.runAsync(() async {
      await c.refrescar();
      final o = c.orqPorId(id!);
      expect(o, isNotNull);
      expect(o!.nombre, 'prueba-alta-movil');
      expect(o.roles, isNotEmpty);
      expect(o.limites.total, greaterThan(0));

      await c.guardarLimites(id!, o.limites.copiar(enParalelo: 2, pasos: 25, cuotaPct: 70));
      final o2 = c.orqPorId(id!)!;
      expect(o2.limites.enParalelo, 2);
      expect(o2.limites.pasos, 25);
      expect(o2.limites.cuotaPct, 70);
      expect(o2.roles, o.roles, reason: 'ajustar límites no toca los roles');

      await c.borrarOrq(id!);
      expect(c.orqPorId(id!), isNull);
    });
    c.dispose();
  }, skip: salto != null);
}
