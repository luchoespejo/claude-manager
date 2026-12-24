import 'package:flutter/material.dart';

import '../textos.dart';
import '../theme.dart';

/// Pantalla provisoria de una pestaña que todavía no se construyó. Existe para que la navegación
/// completa se pueda probar desde la primera etapa, y para que Orquestadores diga "En desarrollo"
/// sin bloquear el resto de la app.
class Pendiente extends StatelessWidget {
  const Pendiente({
    super.key,
    required this.titulo,
    required this.icono,
    this.etiqueta,
    this.detalle,
  });

  final String titulo;
  final IconData icono;

  /// Sin esto dice que todavía no está hecha.
  final String? etiqueta;
  final String? detalle;

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Padding(
          padding: const EdgeInsets.fromLTRB(14, 12, 14, 8),
          child: Text(titulo, style: tt.titleLarge),
        ),
        Expanded(
          child: Center(
            child: Padding(
              padding: const EdgeInsets.symmetric(horizontal: 32),
              child: Column(
                mainAxisSize: MainAxisSize.min,
                children: [
                  Icon(icono, size: 40, color: C.mute),
                  const SizedBox(height: 12),
                  Container(
                    padding: const EdgeInsets.symmetric(
                      horizontal: 10,
                      vertical: 5,
                    ),
                    decoration: BoxDecoration(
                      border: Border.all(color: C.warn.withValues(alpha: 0.5)),
                      borderRadius: BorderRadius.circular(6),
                    ),
                    child: Text(
                      etiqueta ?? T.pronto,
                      style: TextStyle(color: C.warn, fontSize: 11),
                    ),
                  ),
                  if (detalle != null) ...[
                    const SizedBox(height: 12),
                    Text(
                      detalle!,
                      textAlign: TextAlign.center,
                      style: tt.bodySmall,
                    ),
                  ],
                ],
              ),
            ),
          ),
        ),
      ],
    );
  }
}
