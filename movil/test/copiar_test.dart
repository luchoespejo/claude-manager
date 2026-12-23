import 'package:claude_manager_v3/modelos.dart';
import 'package:claude_manager_v3/screens/sesion.dart';
import 'package:claude_manager_v3/textos.dart';
import 'package:claude_manager_v3/theme.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  late List<String> copiado;

  setUp(() {
    copiado = [];
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
        .setMockMethodCallHandler(SystemChannels.platform, (c) async {
          if (c.method == 'Clipboard.setData') {
            copiado.add((c.arguments as Map)['text'] as String);
          }
          return null;
        });
  });
  tearDown(
    () => TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
        .setMockMethodCallHandler(SystemChannels.platform, null),
  );

  Future<void> mostrar(WidgetTester t, String texto) => t.pumpWidget(
    MaterialApp(
      theme: buildTheme(),
      home: Scaffold(
        body: Burbuja(Mensaje(id: 'a1', rol: 'assistant', texto: texto)),
      ),
    ),
  );

  testWidgets('el bloque de código tiene su botón y copia solo el código', (
    t,
  ) async {
    await mostrar(
      t,
      'La URL:\n\n```\nhttp://100.64.0.9:53317/manager.apk\n```\n\nListo.',
    );
    expect(find.byTooltip(T.copiarCodigo), findsOneWidget);
    await t.tap(find.byTooltip(T.copiarCodigo));
    await t.pump();
    expect(copiado.single, 'http://100.64.0.9:53317/manager.apk');
    expect(find.text(T.codigoCopiado), findsOneWidget);
  });

  testWidgets(
    'un párrafo normal no lleva icono de copiar; un bloque de código sí',
    (t) async {
      await mostrar(t, 'Solo texto de conversación, largo o corto.');
      expect(find.byIcon(Icons.copy_outlined), findsNothing);
      await mostrar(t, 'Texto\n\n```\nls -la\n```');
      expect(find.byIcon(Icons.copy_outlined), findsOneWidget);
    },
  );

  testWidgets('el texto del mensaje se puede seleccionar (zona única)', (
    t,
  ) async {
    await mostrar(t, 'uno\n\ndos');
    expect(find.byType(SelectionArea), findsOneWidget);
  });
}
