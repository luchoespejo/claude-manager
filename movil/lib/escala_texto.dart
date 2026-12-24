import 'package:flutter/widgets.dart';
import 'package:shared_preferences/shared_preferences.dart';

import 'idioma.dart';

/// Tamaño de la letra del chat (solo los mensajes: el resto de la app queda como está), a elección de la persona. Se
/// multiplica por el tamaño de letra que ya tenga el teléfono (Ajustes del sistema), no lo reemplaza: quien lo tiene grande
/// por accesibilidad sigue viéndolo grande.
class EscalaTexto extends ValueNotifier<double> {
  EscalaTexto([super.valor = normal]);

  /// Una sola instancia: la lee la raíz de la app y la cambia la pantalla de ajustes.
  static final global = EscalaTexto();

  static const normal = 1.0;

  /// Pasos fijos y no un control libre: pocos valores bien probados, y se ve cuál es el normal.
  static List<(double, String)> get pasos => <(double, String)>[
    (0.9, tr('Chica', 'Small')),
    (normal, 'Normal'),
    (1.15, tr('Grande', 'Large')),
    (1.3, tr('Muy grande', 'Very large')),
  ];

  static const _clave = 'ui_escala_texto';

  /// Envuelve el chat para que sus textos usen este tamaño. Se reconstruye solo al cambiar.
  static Widget aplicar({required Widget Function(BuildContext) hijo}) =>
      ValueListenableBuilder<double>(
        valueListenable: global,
        builder: (context, escala, _) => MediaQuery(
          data: MediaQuery.of(context).copyWith(
            textScaler: TextScaler.linear(
              MediaQuery.textScalerOf(context).scale(1) * escala,
            ).clamp(minScaleFactor: 0.5, maxScaleFactor: 3),
          ),
          child: Builder(builder: hijo),
        ),
      );

  Future<void> cargar() async {
    final p = await SharedPreferences.getInstance();
    final v = p.getDouble(_clave);
    // Un valor guardado que ya no es un paso (de una versión futura o corrupto) vuelve al normal.
    value = pasos.any((x) => x.$1 == v) ? v! : normal;
  }

  Future<void> elegir(double v) async {
    value = v;
    final p = await SharedPreferences.getInstance();
    await p.setDouble(_clave, v);
  }
}
