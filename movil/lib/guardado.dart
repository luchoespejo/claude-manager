import 'dart:convert';

import 'package:shared_preferences/shared_preferences.dart';

/// Lo último que se supo de la PC (carpetas y sesiones), para dibujar algo apenas se abre la app mientras llega lo
/// actualizado. Con mala señal el primer pedido puede tardar y la pantalla quedaba en blanco.
///
/// Guarda solo lo que la app muestra (espacios de trabajo y sesiones): nunca la clave ni nada de los orquestadores.
/// Se borra al desvincular. Si el teléfono no deja guardar, se sigue sin esto: es una comodidad, no un dato.
abstract class Guardado {
  Future<Map<String, dynamic>?> leer();
  Future<void> escribir(Map<String, dynamic> estado);
  Future<void> borrar();
}

class GuardadoPrefs implements Guardado {
  static const _clave = 'ultimo_estado';

  @override
  Future<Map<String, dynamic>?> leer() async {
    try {
      final p = await SharedPreferences.getInstance();
      final t = p.getString(_clave);
      if (t == null) return null;
      return jsonDecode(t) as Map<String, dynamic>;
    } catch (_) {
      return null;
    }
  }

  @override
  Future<void> escribir(Map<String, dynamic> estado) async {
    try {
      final p = await SharedPreferences.getInstance();
      await p.setString(_clave, jsonEncode(estado));
    } catch (_) {
      // sin guardado: se sigue igual
    }
  }

  @override
  Future<void> borrar() async {
    try {
      final p = await SharedPreferences.getInstance();
      await p.remove(_clave);
    } catch (_) {
      // nada que borrar
    }
  }
}
