import 'package:flutter/services.dart';
import 'package:local_auth/local_auth.dart';

import 'preferencias.dart';
import 'textos.dart';

/// La huella (o el bloqueo de pantalla del celular). Va detrás de una clase abstracta para que las pruebas no necesiten
/// un teléfono.
abstract class Huella {
  /// ¿El celular puede pedir huella o bloqueo de pantalla? Sin ninguno configurado no se puede proteger nada.
  Future<bool> disponible();

  /// Muestra la ventana del sistema. `true` si la persona se identificó.
  Future<bool> pedir(String motivo);
}

class HuellaReal implements Huella {
  final _auth = LocalAuthentication();

  @override
  Future<bool> disponible() async {
    try {
      return await _auth.isDeviceSupported();
    } on PlatformException {
      return false;
    }
  }

  @override
  Future<bool> pedir(String motivo) async {
    try {
      // Se acepta también el PIN o patrón del celular: si la huella no anda, no queda bloqueado afuera de sus permisos.
      return await _auth.authenticate(localizedReason: motivo);
    } on LocalAuthException {
      return false;
    } on PlatformException {
      return false;
    }
  }
}

/// Lo que la app protege con la huella: aprobar permisos y abrir la app. Es un solo lugar para que las pantallas
/// pregunten «¿puedo seguir?» sin saber de qué está hecha la protección.
class Seguridad {
  Seguridad({Huella? huella, Preferencias? preferencias})
    : huella = huella ?? HuellaReal(),
      preferencias = preferencias ?? Preferencias();

  final Huella huella;
  Preferencias preferencias;

  /// Antes de aprobar un permiso (o contestar una pregunta, que también habilita a Claude a seguir). Rechazar no pasa por acá:
  /// negarse nunca es peligroso.
  Future<bool> puedeAprobar() async =>
      !preferencias.huellaPermisos || await huella.pedir(T.confirmaHuella);
}
