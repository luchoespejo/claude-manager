import 'dart:ui';

import 'package:flutter/foundation.dart';
import 'package:shared_preferences/shared_preferences.dart';

/// En qué idioma habla la app. Con «sistema» sigue el del teléfono: español si está en español, inglés en cualquier otro.
///
/// Es un dato global y no algo que viaje por el árbol de widgets porque también lo usan los avisos, que corren en otro
/// aislado y sin interfaz. Cada aislado arranca con su propia copia de esta clase: el que muestre textos tiene que
/// llamar antes a [cargar] o a [cargarEnSegundoPlano].
class Idioma {
  static const _clave = 'idioma_app';
  static const sistema = 'sistema';

  static final elegido = ValueNotifier<String>(sistema);

  /// Hasta que alguien lo resuelve, español: es el idioma en que está escrito el código y el que miran las pruebas.
  static bool ingles = false;

  static String get codigo => ingles ? 'en' : 'es';

  /// Lo que se está usando, ya resuelto. Lo escribe la interfaz para los avisos.
  static const _claveEnUso = 'idioma_en_uso';

  /// Lee lo elegido. Lo llama la interfaz al arrancar.
  static Future<void> cargar() async {
    try {
      final p = await SharedPreferences.getInstance();
      elegido.value = p.getString(_clave) ?? sistema;
    } catch (_) {}
    await aplicar();
  }

  /// Para los avisos, que corren sin interfaz. Ahí el idioma del teléfono puede no haber llegado todavía, y adivinarlo
  /// mal sería avisar en inglés a quien usa la app en español: por eso se usa el último que mostró la interfaz.
  static Future<void> cargarEnSegundoPlano() async {
    try {
      final p = await SharedPreferences.getInstance();
      await p.reload();
      ingles = p.getString(_claveEnUso) == 'en';
    } catch (_) {}
  }

  static Future<void> elegir(String id) async {
    // Primero el idioma y después el aviso: quien escucha redibuja con lo que diga [ingles].
    ingles = esIngles(id, PlatformDispatcher.instance.locale);
    elegido.value = id;
    try {
      final p = await SharedPreferences.getInstance();
      await p.setString(_clave, id);
    } catch (_) {}
    await aplicar();
  }

  /// Resuelve el idioma y lo deja anotado para los avisos.
  static Future<void> aplicar() async {
    ingles = esIngles(elegido.value, PlatformDispatcher.instance.locale);
    try {
      final p = await SharedPreferences.getInstance();
      await p.setString(_claveEnUso, codigo);
    } catch (_) {}
  }

  static bool esIngles(String elegido, Locale telefono) => switch (elegido) {
    'es' => false,
    'en' => true,
    _ => telefono.languageCode != 'es',
  };
}

/// Con esta cabecera la PC sabe en qué idioma contestar los errores y los estados.
const cabeceraIdioma = 'Cm-Idioma';

/// Un texto en los dos idiomas. Van juntos a propósito: agregar uno sin el otro no compila.
String tr(String es, String en) => Idioma.ingles ? en : es;
