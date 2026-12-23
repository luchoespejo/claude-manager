import 'package:flutter/foundation.dart';

/// Registro de lo que pasa en la app (conexión, guardado, errores), para poder ver qué falló en el celular sin cables:
/// Ajustes lo muestra y lo copia. Vive en memoria (se pierde al cerrar la app) y guarda solo las últimas líneas.
///
/// Nunca guarda claves: toda línea pasa por [limpiar], que tapa el valor de `k=`.
class Registro extends ChangeNotifier {
  Registro._();

  static final Registro instancia = Registro._();

  static const maximo = 200;
  final List<String> _lineas = [];

  List<String> get lineas => List.unmodifiable(_lineas);

  /// Tapa lo que es secreto: el valor de `k=` (clave de la PC), las claves de Groq (`gsk_…`) y cualquier `Bearer …`.
  static String limpiar(String texto) => texto
      .replaceAll(RegExp(r'k=[^\s&"\)]+'), 'k=…')
      .replaceAll(RegExp(r'gsk_[A-Za-z0-9]+'), 'gsk_…')
      .replaceAll(RegExp(r'Bearer\s+\S+', caseSensitive: false), 'Bearer …');

  void anotar(String texto, {DateTime? ahora}) {
    final t = (ahora ?? DateTime.now()).toIso8601String().substring(11, 19);
    _lineas.add('$t ${limpiar(texto)}');
    if (_lineas.length > maximo) {
      _lineas.removeRange(0, _lineas.length - maximo);
    }
    notifyListeners();
  }

  /// Un pedido que tardó. Solo se anotan los lentos: uno por cada refresco llenaría el registro (guarda 200 líneas) y
  /// taparía los errores. Sin parámetros de la ruta (pueden llevar nombres de carpetas) y con el peso en KB.
  static const umbralLento = Duration(seconds: 1);

  void anotarSiLento(String que, Duration tardo, int bytes) {
    if (tardo < umbralLento) return;
    anotar('Lento: $que · ${segundos(tardo)} · ${(bytes / 1024).round()} KB');
  }

  static String segundos(Duration d) =>
      '${(d.inMilliseconds / 1000).toStringAsFixed(1).replaceAll('.', ',')} s';

  void borrar() {
    _lineas.clear();
    notifyListeners();
  }

  /// Todo el registro como un solo texto, listo para pegar en un mensaje.
  String get texto => _lineas.join('\n');
}
