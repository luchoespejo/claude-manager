import 'package:flutter/material.dart';

import '../textos.dart';
import '../theme.dart';

String reloj(int segundos) =>
    '${segundos ~/ 60}:${(segundos % 60).toString().padLeft(2, '0')}';

/// Punto rojo que late una vez por segundo. Sigue el segundero del dictado en vez de tener su propia animación
/// infinita: así no pelea con las pruebas ni gasta batería, y si hay animaciones desactivadas queda fijo.
class PuntoGrabando extends StatelessWidget {
  const PuntoGrabando({super.key, required this.segundos, this.tamano = 10});

  final int segundos;
  final double tamano;

  @override
  Widget build(BuildContext context) {
    final fijo = MediaQuery.disableAnimationsOf(context);
    return AnimatedOpacity(
      opacity: fijo || segundos.isEven ? 1 : 0.3,
      duration: const Duration(milliseconds: 400),
      child: Container(
        width: tamano,
        height: tamano,
        decoration: BoxDecoration(color: C.bad, shape: BoxShape.circle),
      ),
    );
  }
}

/// Franja que aparece mientras se graba o se pasa a texto, con el mismo alto en las dos etapas para que la hoja no
/// salte. Grabando: punto, tiempo y «Parar» bien visible. Transcribiendo: rueda y aviso.
class BandaDictado extends StatelessWidget {
  const BandaDictado({
    super.key,
    required this.grabando,
    required this.segundos,
    required this.alParar,
  });

  final bool grabando;
  final int segundos;
  final VoidCallback alParar;

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    final color = grabando ? C.bad : C.accent;
    return Container(
      height: 52,
      padding: const EdgeInsets.only(left: 14, right: 6),
      decoration: BoxDecoration(
        color: color.withValues(alpha: 0.12),
        borderRadius: BorderRadius.circular(12),
        border: Border.all(color: color.withValues(alpha: 0.4)),
      ),
      child: Row(
        children: [
          if (grabando) ...[
            PuntoGrabando(segundos: segundos),
            const SizedBox(width: 10),
            Expanded(
              child: Text(
                '${T.grabando} ${reloj(segundos)}',
                style: tt.titleSmall?.copyWith(
                  fontFeatures: const [FontFeature.tabularFigures()],
                ),
              ),
            ),
            FilledButton(
              key: const Key('mic-parar'),
              style: FilledButton.styleFrom(
                backgroundColor: C.bad,
                foregroundColor: C.bg,
                visualDensity: VisualDensity.compact,
              ),
              onPressed: alParar,
              child: const Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  Icon(Icons.stop_rounded, size: 18),
                  SizedBox(width: 4),
                  Text(T.parar),
                ],
              ),
            ),
          ] else ...[
            const SizedBox(
              width: 18,
              height: 18,
              child: CircularProgressIndicator(strokeWidth: 2),
            ),
            const SizedBox(width: 12),
            Expanded(child: Text(T.transcribiendo, style: tt.titleSmall)),
          ],
        ],
      ),
    );
  }
}
