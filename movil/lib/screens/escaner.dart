import 'package:flutter/material.dart';
import 'package:mobile_scanner/mobile_scanner.dart';

import '../textos.dart';
import '../theme.dart';

/// ¿Es el QR de vinculación de la PC? Trae el enlace de entrada (`…/login?k=CLAVE`); cualquier otro código se ignora, así
/// apuntar la cámara a otra cosa no intenta vincular nada raro.
bool esEnlaceDeVinculacion(String? texto) {
  if (texto == null) return false;
  final u = Uri.tryParse(texto.trim());
  return u != null &&
      u.hasScheme &&
      u.host.isNotEmpty &&
      u.path == '/login' &&
      (u.queryParameters['k'] ?? '').isNotEmpty;
}

/// Lee el QR que muestra la PC y devuelve su contenido (el enlace con la clave).
class Escaner extends StatefulWidget {
  const Escaner({super.key});

  @override
  State<Escaner> createState() => _EscanerState();
}

class _EscanerState extends State<Escaner> {
  bool _listo = false;
  bool _ajeno = false;

  @override
  Widget build(BuildContext context) => Scaffold(
    backgroundColor: Colors.black,
    appBar: AppBar(title: const Text(T.escanearTitulo)),
    body: Stack(
      children: [
        MobileScanner(
          onDetect: (captura) {
            final valor = captura.barcodes.firstOrNull?.rawValue;
            if (_listo || valor == null) return;
            if (!esEnlaceDeVinculacion(valor)) {
              if (!_ajeno) setState(() => _ajeno = true);
              return;
            }
            // La cámara sigue viendo el mismo código: se devuelve una sola vez.
            _listo = true;
            Navigator.of(context).pop(valor.trim());
          },
        ),
        Align(
          alignment: Alignment.bottomCenter,
          child: Padding(
            padding: const EdgeInsets.all(24),
            child: Text(
              _ajeno ? T.qrNoEsDeLaPc : T.escanearAyuda,
              style: TextStyle(color: _ajeno ? C.warn : C.fg, fontSize: 14),
            ),
          ),
        ),
      ],
    ),
  );
}
