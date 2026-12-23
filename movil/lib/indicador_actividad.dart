import 'dart:async';

import 'package:flutter/material.dart';

import 'controlador.dart';
import 'textos.dart';
import 'theme.dart';

/// Pasado este tiempo sin que la terminal escriba, una sesión «trabajando» se da por quieta: se frena y se pone en ámbar.
const Duration inactividadMaxima = Duration(seconds: 30);

/// Rama animada que dice si la sesión se mueve de verdad. Una línea con una pelotita que viaja; con dos agentes se divide
/// en dos ramas y con tres o más sigue habiendo dos y la de abajo se engrosa (solo dice «hay gente trabajando», no cuenta).
///
/// Se dibuja con un solo [CustomPainter] y un controlador: no lleva imágenes ni GIF, y se frena sola con «reducir
/// movimiento» o cuando [quieta] es verdadero (ámbar), así la animación nunca afirma una actividad que no existe.
class IndicadorActividad extends StatefulWidget {
  const IndicadorActividad({
    super.key,
    required this.agentes,
    required this.quieta,
    this.ancho = 56,
    this.alto = 24,
  });

  final int agentes;
  final bool quieta;
  final double ancho;
  final double alto;

  @override
  State<IndicadorActividad> createState() => _IndicadorActividadState();
}

class _IndicadorActividadState extends State<IndicadorActividad>
    with SingleTickerProviderStateMixin {
  late final AnimationController _c = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 2200),
  );
  bool _sinMovimiento = false;

  void _sincronizar() {
    final frenar = widget.quieta || _sinMovimiento;
    if (frenar) {
      if (_c.isAnimating) _c.stop();
    } else if (!_c.isAnimating) {
      _c.repeat();
    }
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _sinMovimiento = MediaQuery.disableAnimationsOf(context);
    _sincronizar();
  }

  @override
  void didUpdateWidget(IndicadorActividad old) {
    super.didUpdateWidget(old);
    _sincronizar();
  }

  @override
  void dispose() {
    _c.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final color = widget.quieta ? C.warn : C.ok;
    return ExcludeSemantics(
      child: RepaintBoundary(
        child: CustomPaint(
          size: Size(widget.ancho, widget.alto),
          painter: _PintorRama(
            anim: _c,
            agentes: widget.agentes,
            color: color,
            linea: widget.quieta ? C.warn.withValues(alpha: 0.5) : C.line,
            fondo: C.surface,
            quieta: widget.quieta || _sinMovimiento,
          ),
        ),
      ),
    );
  }
}

class _PintorRama extends CustomPainter {
  _PintorRama({
    required this.anim,
    required this.agentes,
    required this.color,
    required this.linea,
    required this.fondo,
    required this.quieta,
  }) : super(repaint: anim);

  final Animation<double> anim;
  final int agentes;
  final Color color, linea, fondo;
  final bool quieta;

  @override
  void paint(Canvas canvas, Size size) {
    final ramas = agentes >= 2 ? 2 : 1;
    final grueso = agentes >= 3;
    final w = size.width, h = size.height, cy = h / 2;
    final x0 = 5.0, xs = w * 0.34, x1 = w - 5;
    final ys = ramas == 1 ? [cy] : [4.0, h - 4];
    final t = quieta ? 0.42 : anim.value;

    for (var i = 0; i < ys.length; i++) {
      final y = ys[i];
      final ruta = Path()..moveTo(x0, cy);
      if (ramas == 1) {
        ruta.lineTo(x1, y);
      } else {
        ruta
          ..lineTo(xs, cy)
          ..cubicTo(xs + w * 0.2, cy, xs + w * 0.2, y, x1, y);
      }
      canvas.drawPath(
        ruta,
        Paint()
          ..style = PaintingStyle.stroke
          ..strokeCap = StrokeCap.round
          ..strokeWidth = (grueso && i == 1) ? 3.6 : 1.8
          ..color = linea,
      );

      // Desfase por rama para que las pelotitas no viajen en fila.
      final f = ((t - i * 0.18) % 1.0 + 1.0) % 1.0;
      final avance = (f / 0.78).clamp(0.0, 1.0);
      final llega = f >= 0.7 && f <= 0.92;
      canvas.drawCircle(
        Offset(x1, y),
        3.2,
        Paint()..color = (llega && !quieta) ? color : fondo,
      );
      canvas.drawCircle(
        Offset(x1, y),
        3.2,
        Paint()
          ..style = PaintingStyle.stroke
          ..strokeWidth = 1.6
          ..color = color,
      );
      if (f <= 0.86 || quieta) {
        final m = ruta.computeMetrics().first;
        final pos = m.getTangentForOffset(
          m.length * (quieta ? 0.42 : Curves.easeInOut.transform(avance)),
        );
        if (pos != null) {
          canvas.drawCircle(pos.position, 3.4, Paint()..color = color);
        }
      }
    }
    canvas.drawCircle(Offset(x0, cy), 3.4, Paint()..color = color);
  }

  @override
  bool shouldRepaint(_PintorRama o) =>
      o.agentes != agentes ||
      o.color != color ||
      o.quieta != quieta ||
      o.linea != linea ||
      o.fondo != fondo;
}

/// Indicador de la cabecera de la sesión, sin texto: el ícono ya dice qué pasa (se mueve = trabaja, ámbar y quieto = sin
/// actividad). Ocupa siempre el mismo lugar aunque no se vea, para que el título no se corra cuando la sesión empieza o
/// termina. El detalle («Sin actividad · 40 s») queda en la etiqueta de accesibilidad.
///
/// Relee el tiempo sin movimiento cada 3 s porque el servidor lo manda una vez por respuesta y entre una y otra el reloj
/// sigue corriendo.
class EtiquetaActividad extends StatefulWidget {
  const EtiquetaActividad({
    super.key,
    required this.controlador,
    required this.sesionId,
  });

  final Controlador controlador;
  final String sesionId;

  @override
  State<EtiquetaActividad> createState() => _EtiquetaActividadState();
}

class _EtiquetaActividadState extends State<EtiquetaActividad> {
  Timer? _t;

  @override
  void initState() {
    super.initState();
    _t = Timer.periodic(const Duration(seconds: 3), (_) {
      if (mounted) setState(() {});
    });
  }

  @override
  void dispose() {
    _t?.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: widget.controlador,
    builder: (context, _) {
      final s = widget.controlador.sesionPorId(widget.sesionId);
      if (s == null || s.tipo == 'shell') {
        return const SizedBox(width: 64, height: 24);
      }
      // Siempre visible: verde y en movimiento mientras trabaja; naranja y quieto si no hace nada o se trabó.
      // Un comando en segundo plano cuenta como trabajo aunque la sesión haya terminado su turno: no está trabada, espera
      // a que termine (por ejemplo una evaluación larga).
      final enFondo = s.fondo.isNotEmpty;
      final trabaja = s.estado == 'working';
      final inactiva = s.inactiva;
      final quieta = enFondo
          ? false
          : !trabaja || (inactiva != null && inactiva > inactividadMaxima);
      final n = trabaja ? s.agentes.length : 0;
      final texto = enFondo && !trabaja
          ? T.enSegundoPlano
          : !trabaja || quieta
          ? T.sinActividad
          : (n > 0 ? T.trabajandoConAgentes(n) : T.trabajando);
      return Semantics(
        label: texto,
        child: Tooltip(
          message: texto,
          child: SizedBox(
            width: 64,
            child: Center(
              child: IndicadorActividad(agentes: n, quieta: quieta),
            ),
          ),
        ),
      );
    },
  );
}
