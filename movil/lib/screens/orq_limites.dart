import 'package:flutter/foundation.dart' show mapEquals;
import 'package:flutter/material.dart';

import '../controlador.dart';
import '../modelos_orq.dart';
import '../textos.dart';
import '../theme.dart';
import '../widgets.dart';
import 'campos.dart';

/// Una barra con su valor grande y los extremos debajo. Los rangos se eligen con barra, no con botones.
class BarraValor extends StatelessWidget {
  const BarraValor({
    super.key,
    required this.titulo,
    required this.valor,
    required this.min,
    required this.max,
    required this.alCambiar,
    this.paso = 1,
    this.formato,
    this.nota,
    this.etiquetaMin,
    this.etiquetaMax,
  });

  final String titulo;
  final int valor;
  final int min;
  final int max;
  final int paso;
  final ValueChanged<int> alCambiar;
  final String Function(int)? formato;
  final String? nota;
  final String? etiquetaMin;
  final String? etiquetaMax;

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    final f = formato ?? (v) => '$v';
    final divisiones = ((max - min) / paso).round();
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Row(
          children: [
            Expanded(child: Text(titulo, style: tt.bodyMedium)),
            Text(f(valor), style: tt.titleMedium),
          ],
        ),
        Slider(
          value: valor.clamp(min, max).toDouble(),
          min: min.toDouble(),
          max: max.toDouble(),
          divisions: divisiones > 0 ? divisiones : null,
          // El valor aparece sobre el pulgar al arrastrar y un lector de pantalla dice «título: valor», no un porcentaje
          // suelto de la barra.
          label: f(valor),
          semanticFormatterCallback: (v) => '$titulo: ${f(((v - min) / paso).round() * paso + min)}',
          onChanged: (v) => alCambiar(((v - min) / paso).round() * paso + min),
        ),
        Row(
          mainAxisAlignment: MainAxisAlignment.spaceBetween,
          children: [
            Text(etiquetaMin ?? f(min), style: TextStyle(color: C.mute, fontSize: 11)),
            Text(etiquetaMax ?? f(max), style: TextStyle(color: C.mute, fontSize: 11)),
          ],
        ),
        if (nota != null)
          Padding(padding: const EdgeInsets.only(top: 6), child: Text(nota!, style: tt.bodySmall)),
      ],
    );
  }
}

/// Los límites de un orquestador en tres grupos: el plan, cada worker y toda la corrida. Lo usan el alta (paso 3) y
/// el ajuste de uno que ya existe.
class PanelLimites extends StatelessWidget {
  const PanelLimites({
    super.key,
    required this.valor,
    required this.alCambiar,
    this.cuenta,
    this.ventanaPct,
  });

  final LimitesOrq valor;
  final ValueChanged<LimitesOrq> alCambiar;

  /// Etiqueta de la cuenta y cuánto lleva gastado de la ventana de 5 h, si se sabe.
  final String? cuenta;
  final int? ventanaPct;

  @override
  Widget build(BuildContext context) {
    final l = valor;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        const Rotulo(T.orqPlan),
        BarraValor(
          titulo: T.orqFrenarVentana,
          valor: l.cuotaPct,
          min: 50,
          max: 90,
          paso: 5,
          formato: (v) => '$v %',
          nota: [
            if (ventanaPct != null && cuenta != null) '${T.orqHoyEnCuenta(cuenta!, ventanaPct!)}.',
            T.orqFrenarNota,
          ].join(' '),
          alCambiar: (v) => alCambiar(l.copiar(cuotaPct: v)),
        ),
        const Rotulo(T.orqPorWorker),
        BarraValor(
          titulo: T.orqTiempoMax,
          valor: (l.tiempoSeg / 60).round(),
          min: 1,
          max: 30,
          formato: T.orqMin,
          alCambiar: (v) => alCambiar(l.copiar(tiempoSeg: v * 60)),
        ),
        const SizedBox(height: 8),
        BarraValor(
          titulo: T.orqPasosMax,
          valor: l.pasos,
          min: 5,
          max: 100,
          paso: 5,
          nota: T.orqPasosNota,
          alCambiar: (v) => alCambiar(l.copiar(pasos: v)),
        ),
        const Rotulo(T.orqCorrida),
        BarraValor(
          titulo: T.orqEnParalelo,
          valor: l.enParalelo,
          min: 1,
          max: 4,
          alCambiar: (v) => alCambiar(l.copiar(enParalelo: v)),
        ),
        const SizedBox(height: 8),
        BarraValor(
          titulo: T.orqMaxWorkers,
          valor: l.total,
          min: 1,
          max: 6,
          alCambiar: (v) => alCambiar(l.copiar(total: v)),
        ),
        const SizedBox(height: 8),
        BarraValor(
          titulo: T.orqRondas,
          valor: l.rondas,
          min: 1,
          max: 3,
          alCambiar: (v) => alCambiar(l.copiar(rondas: v)),
        ),
      ],
    );
  }
}

/// Hoja para ajustar los límites de un orquestador que ya existe. Valen para los workers que se lancen de ahí en más.
class HojaLimitesOrq extends StatefulWidget {
  const HojaLimitesOrq({super.key, required this.orq, required this.controlador});

  final Orq orq;
  final Controlador controlador;

  @override
  State<HojaLimitesOrq> createState() => _HojaLimitesOrqState();
}

class _HojaLimitesOrqState extends State<HojaLimitesOrq> {
  late LimitesOrq _l = widget.orq.limites;
  bool _guardando = false;

  /// Solo se puede guardar si algo cambió: un «Guardar» siempre activo no dice si hay algo pendiente.
  bool get _hayCambios => !mapEquals(_l.aJson(), widget.orq.limites.aJson());

  Future<void> _guardar() async {
    final nav = Navigator.of(context);
    final msj = ScaffoldMessenger.of(context);
    setState(() => _guardando = true);
    try {
      await widget.controlador.guardarLimites(widget.orq.id, _l);
      msj.showSnackBar(const SnackBar(content: Text(T.orqLimitesGuardados)));
      nav.pop();
    } catch (e) {
      msj.showSnackBar(SnackBar(content: Text(textoDeError(e))));
      if (mounted) setState(() => _guardando = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    final c = widget.controlador;
    final cuenta = c.cuentas.where((x) => x.nombre == widget.orq.cuenta).firstOrNull;
    final pct = c.consumo[widget.orq.cuenta]?.cincoHoras?.pct.round();
    return SafeArea(
      child: ConstrainedBox(
        constraints: BoxConstraints(maxHeight: MediaQuery.sizeOf(context).height * 0.9),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Padding(
              padding: const EdgeInsets.fromLTRB(20, 16, 20, 0),
              child: Text(T.orqLimites, style: tt.titleMedium),
            ),
            Flexible(
              child: ListView(
                padding: const EdgeInsets.fromLTRB(20, 0, 20, 8),
                shrinkWrap: true,
                children: [
                  PanelLimites(
                    valor: _l,
                    alCambiar: (v) => setState(() => _l = v),
                    cuenta: cuenta?.etiqueta ?? widget.orq.cuenta,
                    ventanaPct: pct,
                  ),
                  const SizedBox(height: 8),
                  Text(T.orqLimitesAviso, style: tt.bodySmall),
                ],
              ),
            ),
            Padding(
              padding: const EdgeInsets.fromLTRB(20, 8, 20, 12),
              child: Row(
                children: [
                  Expanded(
                    child: OutlinedButton(
                      onPressed: _guardando ? null : () => Navigator.of(context).pop(),
                      child: const Text(T.cancelar),
                    ),
                  ),
                  const SizedBox(width: 10),
                  Expanded(
                    flex: 2,
                    child: FilledButton(
                      onPressed: _guardando || !_hayCambios ? null : _guardar,
                      child: const Text(T.orqGuardar),
                    ),
                  ),
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }
}
