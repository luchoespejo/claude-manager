import 'dart:ui';

import 'package:claude_manager_v3/idioma.dart';
import 'package:claude_manager_v3/textos.dart';
import 'package:claude_manager_v3/tiempo.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:shared_preferences/shared_preferences.dart';

void main() {
  tearDown(() {
    Idioma.elegido.value = Idioma.sistema;
    Idioma.ingles = false;
  });

  test('sigue al teléfono salvo que se elija uno', () {
    expect(Idioma.esIngles(Idioma.sistema, const Locale('es', 'AR')), isFalse);
    expect(Idioma.esIngles(Idioma.sistema, const Locale('en')), isTrue);
    expect(Idioma.esIngles(Idioma.sistema, const Locale('pt')), isTrue);
    expect(Idioma.esIngles('es', const Locale('en')), isFalse);
    expect(Idioma.esIngles('en', const Locale('es')), isTrue);
  });

  test('lo elegido se guarda y vale para el servicio de avisos', () async {
    SharedPreferences.setMockInitialValues({});
    await Idioma.elegir('en');
    // El otro aislado arranca de cero y solo conoce lo guardado.
    Idioma.elegido.value = Idioma.sistema;
    Idioma.ingles = false;
    await Idioma.cargarEnSegundoPlano();
    expect(Idioma.ingles, isTrue);
    expect(T.avisoTermino('api'), 'api finished');
  });

  test('los textos y las fechas cambian con el idioma', () {
    final ahora = DateTime(2026, 12, 23, 12);
    int antes(Duration d) => ahora.subtract(d).millisecondsSinceEpoch ~/ 1000;
    expect(T.ajustes, 'Ajustes');
    expect(hace(antes(const Duration(days: 40)), ahora: ahora), 'hace 1 mes');
    Idioma.ingles = true;
    expect(T.ajustes, 'Settings');
    expect(hace(antes(const Duration(days: 40)), ahora: ahora), '1 month ago');
    expect(hace(antes(const Duration(days: 90)), ahora: ahora), '3 months ago');
    expect(decimal(1.5), '1.5');
  });
}
