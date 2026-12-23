import 'package:flutter/material.dart';

/// Alto que ocupa hoy la hoja inferior abierta (dictado, adjuntar), sin contar el teclado; 0 si no hay ninguna. El chat de
/// atrás lo suma como margen de abajo: así sube sobre la hoja, igual que con el teclado, y la última pregunta de Claude se
/// sigue viendo mientras se la contesta con un audio.
final altoHojaAbierta = ValueNotifier<double>(0);

/// El contenido de una hoja inferior que tiene campos de texto: sube con el teclado y, si queda poco lugar, se desplaza.
///
/// El alto del teclado se lee con el contexto de la propia hoja. Leerlo con el de la pantalla que la abrió (como estaba)
/// no se actualiza cuando el teclado aparece, y la hoja quedaba tapada justo donde se escribe.
Widget hojaConTeclado(BuildContext hoja, Widget hijo) => Padding(
  padding: EdgeInsets.only(bottom: MediaQuery.viewInsetsOf(hoja).bottom),
  child: SingleChildScrollView(child: _InformaAlto(hijo: hijo)),
);

/// Avisa en [altoHojaAbierta] cuánto mide su hijo (y cada vez que cambia) y lo deja en 0 al cerrarse. El teclado queda afuera
/// de la medida: la pantalla de atrás ya se achica sola con él, y contarlo dos veces la subiría de más.
class _InformaAlto extends StatefulWidget {
  const _InformaAlto({required this.hijo});

  final Widget hijo;

  @override
  State<_InformaAlto> createState() => _InformaAltoState();
}

class _InformaAltoState extends State<_InformaAlto> {
  @override
  void initState() {
    super.initState();
    _medir();
  }

  @override
  void dispose() {
    // Fuera de este cuadro: avisar mientras se desarma el árbol haría reconstruir al chat en medio del desmontaje.
    WidgetsBinding.instance.addPostFrameCallback(
      (_) => altoHojaAbierta.value = 0,
    );
    super.dispose();
  }

  void _medir() => WidgetsBinding.instance.addPostFrameCallback((_) {
    if (!mounted) return;
    final alto = context.size?.height ?? 0;
    if (alto != altoHojaAbierta.value) altoHojaAbierta.value = alto;
  });

  @override
  Widget build(BuildContext context) =>
      NotificationListener<SizeChangedLayoutNotification>(
        onNotification: (_) {
          _medir();
          return false;
        },
        child: SizeChangedLayoutNotifier(child: widget.hijo),
      );
}
