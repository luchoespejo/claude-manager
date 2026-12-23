import 'dart:convert';
import 'dart:io';

import 'package:claude_manager_v3/api.dart';
import 'package:claude_manager_v3/screens/baul.dart';
import 'package:claude_manager_v3/theme.dart';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';

class _Falso {
  late HttpServer srv;
  final guardados = <Map<String, dynamic>>[];
  final borrados = <String>[];
  int statusGuardar = 200;

  Future<String> iniciar() async {
    srv = await HttpServer.bind('127.0.0.1', 0);
    srv.listen((req) async {
      final b = <int>[];
      await for (final c in req) {
        b.addAll(c);
      }
      final cuerpo = utf8.decode(b);
      final r = req.response;
      if (req.method == 'POST' && req.uri.path == '/api/baul') {
        r.statusCode = statusGuardar;
        if (statusGuardar == 200) {
          guardados.add(jsonDecode(cuerpo) as Map<String, dynamic>);
          r.write(jsonEncode({'id': '20260101-101010-x-ab12.json'}));
        } else {
          r.write('el baúl está lleno: borrá ítems viejos');
        }
      } else if (req.method == 'GET' && req.uri.path == '/api/baul') {
        r.write(
          jsonEncode({
            'items': [
              for (final g in guardados)
                {
                  'id': '20260101-101010-${g['titulo']}-ab12.json',
                  'titulo': g['titulo'],
                  'secreto': g['secreto'],
                  'cuenta': g['cuenta'] ?? '',
                  'creado': '2026-01-01T10:10:10-03:00',
                },
            ],
          }),
        );
      } else if (req.method == 'DELETE') {
        borrados.add(req.uri.path);
        guardados.clear();
        r.statusCode = 204;
      } else {
        r.statusCode = 404;
      }
      await r.close();
    });
    return 'http://127.0.0.1:${srv.port}';
  }
}

/// Los pedidos HTTP arrancan en la zona falsa de testWidgets y cada paso (abrir, enviar, leer) solo avanza con un pump:
/// se alterna tiempo real y pump hasta que todo se asienta.
Future<void> esperar(WidgetTester t) async {
  for (var i = 0; i < 8; i++) {
    await t.runAsync(
      () => Future<void>.delayed(const Duration(milliseconds: 40)),
    );
    await t.pump();
  }
  // El HttpClient deja un temporizador de keep-alive de 15 s: se avanza el reloj falso para que no quede pendiente.
  await t.pump(const Duration(seconds: 20));
}

void main() {
  late _Falso falso;
  late Api api;

  setUp(() async {
    // testWidgets reemplaza el HttpClient por uno que contesta 400 a todo: acá se necesita el de verdad.
    HttpOverrides.global = null;
    falso = _Falso();
    api = Api()..usarLocal(await falso.iniciar(), 'T');
  });
  tearDown(() => falso.srv.close(force: true));

  Future<void> abrir(WidgetTester t) async {
    t.view
      ..physicalSize = const Size(800, 2000)
      ..devicePixelRatio = 1;
    addTearDown(t.view.reset);
    await t.pumpWidget(
      MaterialApp(
        theme: buildTheme(),
        home: PantallaBaul(api: api),
      ),
    );
    await esperar(t);
  }

  testWidgets(
    'guardar manda título, texto y marca de secreto, y lista el título',
    (t) async {
      await abrir(t);
      expect(find.text('No hay nada guardado'), findsOneWidget);
      await t.enterText(find.byKey(const Key('baul-titulo')), 'clave');
      await t.enterText(find.byKey(const Key('baul-texto')), 'gsk_ABC');
      await t.tap(find.byKey(const Key('baul-secreto')));
      await t.pump();
      await t.tap(find.byKey(const Key('baul-guardar')));
      await esperar(t);
      expect(falso.guardados.single, {
        'titulo': 'clave',
        'texto': 'gsk_ABC',
        'secreto': true,
      });
      expect(find.text('Guardado en el baúl de la PC'), findsOneWidget);
      expect(find.text('clave'), findsOneWidget, reason: 'aparece en la lista');
      expect(
        find.text('gsk_ABC'),
        findsNothing,
        reason: 'el texto no se muestra de vuelta',
      );
      expect(find.byIcon(Icons.lock_outline), findsOneWidget);
    },
  );

  testWidgets('sin texto el botón Guardar está apagado', (t) async {
    await abrir(t);
    final b = t.widget<FilledButton>(find.byKey(const Key('baul-guardar')));
    expect(b.onPressed, isNull);
  });

  testWidgets('el texto de un secreto se oculta mientras se escribe', (
    t,
  ) async {
    await abrir(t);
    await t.tap(find.byKey(const Key('baul-secreto')));
    await t.pump();
    final campo = t.widget<TextField>(find.byKey(const Key('baul-texto')));
    expect(campo.obscureText, isTrue);
    expect(
      campo.maxLines,
      1,
      reason: 'Flutter no admite un campo oculto multilínea',
    );
  });

  testWidgets('un error del servidor se dice y no borra lo escrito', (t) async {
    falso.statusGuardar = 507;
    await abrir(t);
    await t.enterText(find.byKey(const Key('baul-texto')), 'algo');
    await t.pump();
    await t.tap(find.byKey(const Key('baul-guardar')));
    await esperar(t);
    expect(find.textContaining('lleno'), findsOneWidget);
    expect(find.text('algo'), findsOneWidget);
  });

  testWidgets('borrar un ítem llama al servidor y actualiza la lista', (
    t,
  ) async {
    falso.guardados.add({'titulo': 'vieja', 'secreto': false});
    await abrir(t);
    expect(find.text('vieja'), findsOneWidget);
    await t.tap(find.byIcon(Icons.delete_outline));
    await esperar(t);
    expect(falso.borrados.single, startsWith('/api/baul/2026'));
    expect(find.text('vieja'), findsNothing);
  });
}
