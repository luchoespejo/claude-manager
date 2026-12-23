import 'package:claude_manager_v3/escala_texto.dart';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:shared_preferences/shared_preferences.dart';

void main() {
  setUp(() {
    SharedPreferences.setMockInitialValues({});
    EscalaTexto.global.value = EscalaTexto.normal;
  });

  test('se guarda y se vuelve a leer', () async {
    await EscalaTexto.global.elegir(1.3);
    EscalaTexto.global.value = EscalaTexto.normal;
    await EscalaTexto.global.cargar();
    expect(EscalaTexto.global.value, 1.3);
  });

  test('un valor guardado que no es un paso vuelve al normal', () async {
    SharedPreferences.setMockInitialValues({'ui_escala_texto': 7.0});
    await EscalaTexto.global.cargar();
    expect(EscalaTexto.global.value, EscalaTexto.normal);
  });

  testWidgets('solo lo envuelto cambia de tamaño y suma lo del sistema', (
    t,
  ) async {
    double? dentro, fuera;
    await t.pumpWidget(
      MaterialApp(
        home: MediaQuery(
          data: const MediaQueryData(textScaler: TextScaler.linear(1.1)),
          child: Builder(
            builder: (c) {
              fuera = MediaQuery.textScalerOf(c).scale(10);
              return EscalaTexto.aplicar(
                hijo: (c2) {
                  dentro = MediaQuery.textScalerOf(c2).scale(10);
                  return const SizedBox();
                },
              );
            },
          ),
        ),
      ),
    );
    EscalaTexto.global.value = 1.3;
    await t.pump();
    expect(fuera, closeTo(11, 0.01), reason: 'el resto de la app no cambia');
    expect(dentro, closeTo(11 * 1.3, 0.01));
  });
}
