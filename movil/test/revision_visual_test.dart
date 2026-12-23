import 'package:claude_manager_v3/api.dart';
import 'package:claude_manager_v3/modelos_orq.dart';
import 'package:claude_manager_v3/screens/orq_limites.dart';
import 'package:claude_manager_v3/textos.dart';
import 'package:claude_manager_v3/theme.dart';
import 'package:claude_manager_v3/widgets.dart';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  test(
    'textoDeError saca el prefijo técnico y respeta el mensaje del servidor',
    () {
      expect(textoDeError(Exception('se cayó')), 'se cayó');
      expect(textoDeError(StateError('mal estado')), 'mal estado');
      expect(textoDeError(ApiError(500, 'roto')), 'roto');
      expect(textoDeError(ApiError(500, '')), T.noSePudo);
      expect(textoDeError(Exception('')), T.noSePudo);
    },
  );

  testWidgets('confirmarAccion devuelve true solo con el botón de la acción', (
    t,
  ) async {
    bool? r;
    await t.pumpWidget(
      MaterialApp(
        theme: buildTheme(),
        home: Builder(
          builder: (context) => TextButton(
            onPressed: () async => r = await confirmarAccion(
              context,
              titulo: '¿Seguro?',
              accion: 'Borrar',
            ),
            child: const Text('abrir'),
          ),
        ),
      ),
    );
    await t.tap(find.text('abrir'));
    await t.pumpAndSettle();
    await t.tap(find.text(T.cancelar));
    await t.pumpAndSettle();
    expect(r, isFalse);
    await t.tap(find.text('abrir'));
    await t.pumpAndSettle();
    await t.tap(find.text('Borrar'));
    await t.pumpAndSettle();
    expect(r, isTrue);
  });

  testWidgets('las barras de límites llevan su valor como etiqueta', (t) async {
    t.view
      ..physicalSize = const Size(800, 2600)
      ..devicePixelRatio = 1;
    addTearDown(t.view.reset);
    await t.pumpWidget(
      MaterialApp(
        theme: buildTheme(),
        home: Scaffold(
          body: ListView(
            children: [
              PanelLimites(valor: const LimitesOrq(), alCambiar: (_) {}),
            ],
          ),
        ),
      ),
    );
    // Ventana al 80 %: la etiqueta del pulgar dice «80 %», no un número suelto.
    expect(t.widget<Slider>(find.byType(Slider).first).label, '80 %');
  });
}
