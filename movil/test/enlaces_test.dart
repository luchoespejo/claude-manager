import 'package:claude_manager_v3/chat.dart';
import 'package:claude_manager_v3/enlaces.dart';
import 'package:claude_manager_v3/textos.dart';
import 'package:claude_manager_v3/theme.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_markdown_plus/flutter_markdown_plus.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:markdown/markdown.dart' as md;

Widget _envolver(Widget w) => MaterialApp(
  theme: buildTheme(),
  home: Scaffold(body: w),
);

void main() {
  test('solo http y https cuentan como enlace seguro', () {
    expect(esEnlaceSeguro('https://pc.ts.net/x?a=1'), isTrue);
    expect(esEnlaceSeguro(' http://a.com '), isTrue);
    expect(esEnlaceSeguro('javascript:alert(1)'), isFalse);
    expect(esEnlaceSeguro('intent://x#Intent;end'), isFalse);
    expect(esEnlaceSeguro('file:///etc/passwd'), isFalse);
    expect(esEnlaceSeguro('https://'), isFalse);
    expect(esEnlaceSeguro(null), isFalse);
  });

  group('hoja de enlace', () {
    late List<Uri> abiertos;
    String? copiado;
    setUp(() {
      abiertos = [];
      copiado = null;
      abrirEnNavegador = (u) async {
        abiertos.add(u);
        return true;
      };
    });

    Future<void> abrirHoja(WidgetTester t, String href) async {
      t.binding.defaultBinaryMessenger.setMockMethodCallHandler(
        SystemChannels.platform,
        (call) async {
          if (call.method == 'Clipboard.setData') {
            copiado = (call.arguments as Map)['text'] as String;
          }
          return null;
        },
      );
      await t.pumpWidget(
        _envolver(
          Builder(
            builder: (c) => TextButton(
              onPressed: () => mostrarHojaEnlace(c, href),
              child: const Text('ir'),
            ),
          ),
        ),
      );
      await t.tap(find.text('ir'));
      await t.pumpAndSettle();
    }

    testWidgets('Abrir lo manda al navegador', (t) async {
      await abrirHoja(t, 'https://ejemplo.com/a');
      await t.tap(find.text(T.abrir));
      await t.pumpAndSettle();
      expect(abiertos.single.toString(), 'https://ejemplo.com/a');
    });

    testWidgets('Copiar lo deja en el portapapeles y avisa', (t) async {
      await abrirHoja(t, 'https://ejemplo.com/a');
      await t.tap(find.text(T.copiar));
      await t.pumpAndSettle();
      expect(copiado, 'https://ejemplo.com/a');
      expect(find.text(T.enlaceCopiado), findsOneWidget);
      expect(abiertos, isEmpty);
    });

    testWidgets('un enlace que no es http(s) no abre ninguna hoja', (t) async {
      await abrirHoja(t, 'javascript:alert(1)');
      expect(find.text(T.abrir), findsNothing);
    });
  });

  group('texto con enlaces', () {
    testWidgets(
      'tocar una dirección dentro del texto ofrece abrirla o copiarla',
      (t) async {
        await t.pumpWidget(
          _envolver(
            const TextoConEnlaces('mirá https://ejemplo.com/x y decime'),
          ),
        );
        await t.tapOnText(find.textRange.ofSubstring('https://ejemplo.com/x'));
        await t.pumpAndSettle();
        expect(find.text(T.abrir), findsOneWidget);
        expect(find.text(T.copiar), findsOneWidget);
      },
    );

    testWidgets('un texto sin direcciones se ve igual y no ofrece nada', (
      t,
    ) async {
      await t.pumpWidget(_envolver(const TextoConEnlaces('hola, sin enlaces')));
      expect(find.textContaining('sin enlaces'), findsOneWidget);
    });
  });

  testWidgets(
    'en las respuestas de Claude, una dirección suelta también es enlace',
    (t) async {
      String? tocado;
      await t.pumpWidget(
        _envolver(
          MarkdownBody(
            data: 'Entrá a https://ejemplo.com/doc y listo. O [acá](https://otro.com).',
            extensionSet: md.ExtensionSet.gitHubFlavored,
            onTapLink: (_, href, _) => tocado = href,
          ),
        ),
      );
      await t.tapOnText(find.textRange.ofSubstring('https://ejemplo.com/doc'));
      expect(tocado, 'https://ejemplo.com/doc');
      await t.tapOnText(find.textRange.ofSubstring('acá'));
      expect(tocado, 'https://otro.com');
    },
  );

  test('Enviado se importa sin ruido (sanidad del paquete)', () {
    expect(Enviado('x').texto, 'x');
  });
}
