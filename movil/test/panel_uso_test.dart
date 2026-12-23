import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';

import 'package:claude_manager_v3/modelos.dart';
import 'package:claude_manager_v3/screens/panel_uso.dart';
import 'package:claude_manager_v3/theme.dart';

Sesion _sesion({int? contexto, Map<String, dynamic>? cache}) => Sesion.desde({
  'id': 's1',
  'name': 'claude-manager',
  'profile': 'Work',
  'status': {'context': ?contexto, 'cache': ?cache},
});

Widget _app(Widget h) => MaterialApp(
  theme: buildTheme(),
  home: Scaffold(body: h),
);

void main() {
  // El medidor calcula «en cuánto se renueva» con la hora real, así que el test parte de ella.
  final ahora = DateTime.fromMillisecondsSinceEpoch(
    DateTime.now().millisecondsSinceEpoch,
  );
  final cuenta = ConsumoCuenta(
    cincoHoras: Ventana(
      pct: 45,
      renueva: ahora.add(const Duration(hours: 1, minutes: 10)),
    ),
    semana: Ventana(
      pct: 13,
      renueva: ahora.add(const Duration(days: 3, hours: 2)),
    ),
    actualizado: ahora.subtract(const Duration(minutes: 5)),
  );

  testWidgets(
    'muestra contexto, los dos límites, cuándo se renuevan y la edad del dato',
    (t) async {
      await t.pumpWidget(
        _app(
          PanelUso(
            sesion: _sesion(contexto: 62),
            consumo: cuenta,
            ahora: ahora,
          ),
        ),
      );
      expect(find.text('62%'), findsOneWidget);
      expect(find.text('45%'), findsOneWidget);
      expect(find.text('13%'), findsOneWidget);
      expect(find.textContaining('Se renueva 1 h'), findsOneWidget);
      expect(find.textContaining('Se renueva 3 d'), findsOneWidget);
      expect(find.text('Dato de hace 5 min'), findsOneWidget);
    },
  );

  testWidgets('sin datos de la cuenta lo dice y no inventa barras', (t) async {
    await t.pumpWidget(
      _app(PanelUso(sesion: _sesion(), consumo: null, ahora: ahora)),
    );
    expect(find.textContaining('Todavía no hay datos'), findsOneWidget);
    expect(find.byType(LinearProgressIndicator), findsNothing);
  });

  Map<String, dynamic> cache(Duration yaPaso, {int ttl = 3600}) => {
    'tokens': 143810,
    'ttl': ttl,
    'at': ahora.subtract(yaPaso).millisecondsSinceEpoch,
  };

  testWidgets('la caché viva muestra cuánto falta y cuántos tokens tiene', (
    t,
  ) async {
    await t.pumpWidget(
      _app(
        PanelUso(
          sesion: _sesion(cache: cache(const Duration(minutes: 20))),
          ahora: ahora,
        ),
      ),
    );
    expect(find.textContaining('Vence en 40 min'), findsOneWidget);
    expect(find.textContaining('144 mil tokens'), findsOneWidget);
  });

  testWidgets(
    'con la caché vencida avisa que el próximo mensaje recarga todo',
    (t) async {
      await t.pumpWidget(
        _app(
          PanelUso(
            sesion: _sesion(cache: cache(const Duration(minutes: 6), ttl: 300)),
            ahora: ahora,
          ),
        ),
      );
      expect(find.textContaining('Venció'), findsOneWidget);
      expect(find.textContaining('Vence en'), findsNothing);
    },
  );

  test('CacheSesion.desde ignora datos incompletos', () {
    expect(CacheSesion.desde(null), isNull);
    expect(CacheSesion.desde({'tokens': 5}), isNull);
  });
}
