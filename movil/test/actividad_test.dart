import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';

import 'package:claude_manager_v3/api.dart';
import 'package:claude_manager_v3/controlador.dart';
import 'package:claude_manager_v3/indicador_actividad.dart';
import 'package:claude_manager_v3/modelos.dart';
import 'package:claude_manager_v3/textos.dart';

Sesion _con({int? idleMs, int agentes = 0}) => Sesion.desde({
  'id': 's1',
  'state': 'working',
  'idleMs': ?idleMs,
  'agents': [
    for (var i = 0; i < agentes; i++) {'id': 'a$i', 'type': 'x'},
  ],
});

void main() {
  test('inactiva suma lo que pasó desde que llegó la respuesta', () async {
    final s = _con(idleMs: 5000);
    await Future<void>.delayed(const Duration(milliseconds: 120));
    expect(s.inactiva!.inMilliseconds, inInclusiveRange(5100, 6500));
    expect(_con().inactiva, isNull);
  });

  test('pasados 30 s sin movimiento se considera quieta', () {
    expect(_con(idleMs: 29000).inactiva! > inactividadMaxima, isFalse);
    expect(_con(idleMs: 41000).inactiva! > inactividadMaxima, isTrue);
  });

  testWidgets('dibuja con 0, 2 y 3 agentes y se frena en ámbar', (t) async {
    for (final n in [0, 2, 3]) {
      await t.pumpWidget(
        MaterialApp(
          home: Scaffold(body: IndicadorActividad(agentes: n, quieta: false)),
        ),
      );
      await t.pump(const Duration(milliseconds: 700));
      expect(find.byType(IndicadorActividad), findsOneWidget);
    }
    await t.pumpWidget(
      const MaterialApp(
        home: Scaffold(body: IndicadorActividad(agentes: 2, quieta: true)),
      ),
    );
    // Quieta: no queda ninguna animación pendiente, así que pumpAndSettle termina.
    await t.pumpAndSettle();
  });

  testWidgets('con un comando en segundo plano no dice «Sin actividad» aunque la sesión haya terminado su turno', (t) async {
    Future<void> montar(Map<String, dynamic> extra) async {
      final c = Controlador(Api())
        ..estado = Estado(
          boot: 'b',
          workspaces: [],
          sesiones: [
            Sesion.desde({'id': 's1', 'kind': 'claude', 'state': 'done', ...extra}),
          ],
        );
      await t.pumpWidget(
        MaterialApp(
          home: Scaffold(body: EtiquetaActividad(controlador: c, sesionId: 's1')),
        ),
      );
    }

    await montar({});
    expect(find.bySemanticsLabel(T.sinActividad), findsOneWidget);
    await montar({
      'background': [
        {'id': 'bk1', 'desc': 'Correr e2e', 'since': 1},
      ],
    });
    expect(find.bySemanticsLabel(T.enSegundoPlano), findsOneWidget);
    await t.pumpWidget(const SizedBox());
  });
}
