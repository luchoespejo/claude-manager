import 'package:shared_preferences/shared_preferences.dart';

/// Qué avisos quiere la persona y cómo se protegen. Se guardan en el teléfono y los lee tanto la interfaz como el
/// servicio de avisos (que corre en otro aislado: por eso `recargar` antes de cada lectura, para ver lo último que
/// se guardó desde la interfaz).
class Preferencias {
  Preferencias({
    this.permisos = true,
    this.sesionTermino = true,
    this.noMolestar = false,
    this.huellaPermisos = false,
    this.bloquearAlAbrir = false,
  });

  /// Avisar cuando una sesión pide permiso o hace una pregunta.
  bool permisos;

  /// Avisar cuando una sesión termina o espera una respuesta.
  bool sesionTermino;

  /// Silenciar de noche (los permisos igual avisan: una sesión parada esperando no puede esperar a la mañana sin que lo sepas).
  bool noMolestar;

  /// Exigir la huella para aprobar un permiso. Con esto activo, el aviso no trae botones: hay que abrir la app.
  bool huellaPermisos;

  /// Pedir la huella al abrir la app.
  bool bloquearAlAbrir;

  static const horaDesde = 23;
  static const horaHasta = 7;

  static Future<Preferencias> cargar({bool recargar = false}) async {
    final p = await SharedPreferences.getInstance();
    if (recargar) await p.reload();
    return Preferencias(
      permisos: p.getBool('av_permisos') ?? true,
      sesionTermino: p.getBool('av_termino') ?? true,
      noMolestar: p.getBool('av_noche') ?? false,
      huellaPermisos: p.getBool('seg_huella_permisos') ?? false,
      bloquearAlAbrir: p.getBool('seg_bloquear') ?? false,
    );
  }

  Future<void> guardar() async {
    final p = await SharedPreferences.getInstance();
    await p.setBool('av_permisos', permisos);
    await p.setBool('av_termino', sesionTermino);
    await p.setBool('av_noche', noMolestar);
    await p.setBool('seg_huella_permisos', huellaPermisos);
    await p.setBool('seg_bloquear', bloquearAlAbrir);
  }

  /// ¿Estamos en la franja silenciosa (23:00 a 07:00)? Cruza la medianoche, por eso es «desde o hasta» y no un rango.
  bool enSilencio(DateTime ahora) =>
      noMolestar && (ahora.hour >= horaDesde || ahora.hour < horaHasta);
}
