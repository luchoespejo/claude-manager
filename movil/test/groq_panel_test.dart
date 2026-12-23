import 'package:claude_manager_v3/api.dart';
import 'package:claude_manager_v3/controlador.dart';
import 'package:claude_manager_v3/groq.dart';
import 'package:claude_manager_v3/screens/ajustes.dart';
import 'package:claude_manager_v3/seguridad.dart';
import 'package:claude_manager_v3/textos.dart';
import 'package:claude_manager_v3/theme.dart';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:shared_preferences/shared_preferences.dart';

class _Clave implements AlmacenClave {
  String? valor;
  @override
  Future<String?> leer() async => valor;
  @override
  Future<void> guardar(String c) async => valor = c;
  @override
  Future<void> borrar() async => valor = null;
}

class _ApiPc extends Api {
  _ApiPc() {
    base = 'http://x';
    cookie = 'c=1';
  }
  @override
  Future<dynamic> obtener(String ruta) async => ruta == '/api/permissions'
      ? []
      : {'boot': 'b', 'workspaces': [], 'sessions': []};
}

void main() {
  late _Clave clave;

  setUp(() {
    SharedPreferences.setMockInitialValues({});
    clave = _Clave();
    Groq.global = Groq(almacen: clave);
  });

  Future<void> abrir(WidgetTester t) async {
    t.view
      ..physicalSize = const Size(800, 3000)
      ..devicePixelRatio = 1;
    addTearDown(t.view.reset);
    final c = Controlador(_ApiPc());
    await t.runAsync(c.refrescar);
    await t.pumpWidget(
      MaterialApp(
        theme: buildTheme(),
        home: Ajustes(
          controlador: c,
          alDesvincular: () {},
          seguridad: Seguridad(),
        ),
      ),
    );
    await t.runAsync(
      () => Future<void>.delayed(const Duration(milliseconds: 50)),
    );
    await t.pump();
  }

  testWidgets('sin clave: pide la clave y no muestra interruptor ni cupo', (
    t,
  ) async {
    await abrir(t);
    expect(find.text(T.groqSinClave), findsOneWidget);
    expect(find.byKey(const Key('campo-groq')), findsOneWidget);
    expect(find.byKey(const Key('groq-activa')), findsNothing);
    expect(find.byKey(const Key('groq-cupo')), findsNothing);
  });

  testWidgets('con clave: estado conectado, interruptor y sin caja de clave', (
    t,
  ) async {
    clave.valor = 'gsk_X';
    await abrir(t);
    expect(find.text(T.groqConectado), findsOneWidget);
    expect(find.byKey(const Key('groq-activa')), findsOneWidget);
    expect(
      find.byKey(const Key('campo-groq')),
      findsNothing,
      reason: 'ya no hace falta la caja vacía',
    );
    expect(find.text(T.groqCupoSinDato), findsOneWidget);
    expect(find.text(T.groqCambiarClave), findsOneWidget);
  });

  testWidgets('apagar el interruptor cambia el estado y se recuerda', (
    t,
  ) async {
    clave.valor = 'gsk_X';
    await abrir(t);
    await t.tap(find.byKey(const Key('groq-activa')));
    await t.pump();
    expect(Groq.global.activa, isFalse);
    expect(find.text(T.groqConectadoApagado), findsOneWidget);
    expect(find.text(T.groqDictarConOff), findsOneWidget);
    final p = await SharedPreferences.getInstance();
    expect(p.getBool('dictado_groq_activo'), isFalse);
  });

  testWidgets('con cupo conocido muestra restantes y barra', (t) async {
    clave.valor = 'gsk_X';
    Groq.global.cupo = CupoGroq(
      limite: 2000,
      restantes: 1500,
      cuando: DateTime.now(),
    );
    await abrir(t);
    expect(find.byKey(const Key('groq-cupo')), findsOneWidget);
    expect(find.text('1500 de 2000'), findsOneWidget);
    final barra = t.widget<LinearProgressIndicator>(
      find.descendant(
        of: find.byKey(const Key('groq-cupo')),
        matching: find.byType(LinearProgressIndicator),
      ),
    );
    expect(barra.value, 0.75);
  });

  testWidgets('«Cambiar clave» muestra la caja y «Cancelar» la esconde', (
    t,
  ) async {
    clave.valor = 'gsk_X';
    await abrir(t);
    await t.tap(find.byKey(const Key('groq-cambiar')));
    await t.pump();
    expect(find.byKey(const Key('campo-groq')), findsOneWidget);
    await t.tap(find.text(T.groqCancelar));
    await t.pump();
    expect(find.byKey(const Key('campo-groq')), findsNothing);
  });
}
