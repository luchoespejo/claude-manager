import 'package:claude_manager_v3/api.dart';
import 'package:claude_manager_v3/screens/aviso_arranque.dart';
import 'package:claude_manager_v3/textos.dart';
import 'package:claude_manager_v3/theme.dart';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';

class _Api extends Api {
  _Api(this.prompt, {this.pantalla = ''}) {
    base = 'http://100.64.0.1:8790';
    cookie = 'c=1';
  }

  String prompt;
  final String pantalla;
  final enviados = <String>[];

  @override
  Future<dynamic> obtener(String ruta) async => [
    {'id': 's1', 'prompt': prompt, 'screen': pantalla},
  ];

  @override
  Future<dynamic> enviar(String metodo, String ruta, [Object? cuerpo]) async {
    enviados.add('$metodo $ruta $cuerpo');
    prompt = '';
  }
}

Widget _app(Api api) => MaterialApp(
  theme: buildTheme(),
  home: Scaffold(
    body: AvisoArranque(api: api, sesionId: 's1', cwd: '/home/x/orquestador'),
  ),
);

void main() {
  testWidgets(
    'diálogo de confianza: muestra la carpeta y confía con un toque',
    (t) async {
      final api = _Api('trust');
      await t.pumpWidget(_app(api));
      await t.pump(const Duration(seconds: 3));
      await t.pump();
      expect(find.text(T.confianzaTitulo), findsOneWidget);
      expect(find.text('/home/x/orquestador'), findsOneWidget);
      await t.tap(find.byKey(const Key('confianza-si')));
      await t.pump();
      expect(api.enviados.single, contains('POST /api/m/trust/s1'));
      expect(api.enviados.single, contains('accept: true'));
      expect(find.text(T.confianzaTitulo), findsNothing);
      await t.pumpWidget(const SizedBox());
    },
  );

  testWidgets('«No confiar» manda accept false', (t) async {
    final api = _Api('trust');
    await t.pumpWidget(_app(api));
    await t.pump(const Duration(seconds: 3));
    await t.pump();
    await t.tap(find.byKey(const Key('confianza-no')));
    await t.pump();
    expect(api.enviados.single, contains('accept: false'));
    await t.pumpWidget(const SizedBox());
  });

  testWidgets('un diálogo desconocido muestra lo que dice la terminal', (
    t,
  ) async {
    await t.pumpWidget(_app(_Api('other', pantalla: '¿Querés seguir? (s/n)')));
    await t.pump(const Duration(seconds: 3));
    await t.pump();
    expect(find.text(T.arranquePideTitulo), findsOneWidget);
    expect(find.text('¿Querés seguir? (s/n)'), findsOneWidget);
    expect(find.byKey(const Key('confianza-si')), findsNothing);
    await t.pumpWidget(const SizedBox());
  });

  testWidgets('sin diálogo no se ve nada', (t) async {
    await t.pumpWidget(_app(_Api('')));
    await t.pump(const Duration(seconds: 3));
    await t.pump();
    expect(find.byKey(const Key('aviso-arranque')), findsNothing);
    await t.pumpWidget(const SizedBox());
  });

  test('motivoBloqueo dice algo humano', () {
    expect(T.motivoBloqueo('trust'), T.bloqueoConfianza);
    expect(T.motivoBloqueo('other'), T.bloqueoOtro);
    expect(T.motivoBloqueo('raro'), 'raro');
  });
}
