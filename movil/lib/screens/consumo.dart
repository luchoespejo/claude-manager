import 'package:flutter/material.dart';

import '../controlador.dart';
import '../idioma.dart';
import '../modelos.dart';
import '../seguridad.dart';
import '../textos.dart';
import '../theme.dart';
import 'ajustes.dart';
import '../widgets.dart';
import 'pendiente.dart';

/// Texto corto de cuánto falta para `fin`: «40 min», «3 h 40 min», «2 d 5 h»; «ya se renovó» si pasó. `ahora` se fija en pruebas.
String enCuanto(DateTime fin, {DateTime? ahora}) {
  final min = fin.difference(ahora ?? DateTime.now()).inMinutes;
  if (min <= 0) return tr('ya se renovó', 'already renewed');
  if (min < 60) return '$min min';
  if (min < 1440) {
    return '${min ~/ 60} h ${(min % 60).toString().padLeft(2, '0')} min';
  }
  return '${min ~/ 1440} d ${(min % 1440) ~/ 60} h';
}

/// Color de la barra según qué tan llena está: aviso desde el 70 % y alerta desde el 90 %.
Color colorDeUso(double pct) => pct >= 90 ? C.bad : (pct >= 70 ? C.warn : C.ok);

/// Pestaña Consumo: cuánto lleva gastado cada cuenta de su límite de 5 horas y del semanal, y qué sesiones están
/// trabajando. Los datos son los que Claude Code le pasa a la PC; no se leen credenciales.
class Consumo extends StatelessWidget {
  const Consumo({
    super.key,
    required this.controlador,
    required this.alDesvincular,
    required this.seguridad,
  });

  final Controlador controlador;
  final Seguridad seguridad;

  /// Se llama cuando, desde Ajustes, la persona desvincula el celular.
  final VoidCallback alDesvincular;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: controlador,
    builder: (context, _) {
      final tt = Theme.of(context).textTheme;
      final trabajando = [
        for (final s in controlador.estado?.sesiones ?? const <Sesion>[])
          if (s.estado == 'working' && s.viva) s,
      ];
      return ListView(
        padding: const EdgeInsets.only(bottom: 16),
        children: [
          Padding(
            padding: const EdgeInsets.fromLTRB(14, 12, 6, 4),
            child: Row(
              children: [
                Expanded(child: Text(T.consumoTitulo, style: tt.titleLarge)),
                IconButton(
                  tooltip: T.ajustes,
                  icon: Badge(
                    isLabelVisible: controlador.versionNueva != null,
                    backgroundColor: C.accent,
                    child: Icon(Icons.settings_outlined, color: C.mute),
                  ),
                  onPressed: () => Navigator.of(context).push(
                    MaterialPageRoute<void>(
                      builder: (_) => Ajustes(
                        controlador: controlador,
                        alDesvincular: alDesvincular,
                        seguridad: seguridad,
                      ),
                    ),
                  ),
                ),
              ],
            ),
          ),
          for (final c in controlador.cuentas)
            _TarjetaCuenta(cuenta: c, consumo: controlador.consumo[c.nombre]),
          if (trabajando.isNotEmpty) ...[
            Padding(
              padding: const EdgeInsets.fromLTRB(14, 16, 14, 6),
              child: Text(
                T.quienConsume.toUpperCase(),
                style: TextStyle(
                  color: C.mute,
                  fontSize: 11,
                  letterSpacing: 0.6,
                ),
              ),
            ),
            for (final s in trabajando)
              _FilaTrabajando(sesion: s, controlador: controlador),
          ],
          _Tokens(),
        ],
      );
    },
  );
}

class _TarjetaCuenta extends StatelessWidget {
  const _TarjetaCuenta({required this.cuenta, required this.consumo});

  final Cuenta cuenta;
  final ConsumoCuenta? consumo;

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    final color = cuenta.nombre == 'work'
        ? C.work
        : (cuenta.nombre == 'personal' ? C.personal : C.accent);
    return Container(
      margin: const EdgeInsets.fromLTRB(14, 8, 14, 0),
      padding: const EdgeInsets.all(14),
      decoration: BoxDecoration(
        color: C.surface,
        border: Border.all(color: C.line),
        borderRadius: BorderRadius.circular(12),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              Icon(Icons.circle, size: 9, color: color),
              const SizedBox(width: 8),
              Expanded(child: Text(cuenta.etiqueta, style: tt.titleMedium)),
              if (consumo?.actualizado != null)
                Text(
                  T.actualizado(haceDesde(consumo!.actualizado!)),
                  style: tt.bodySmall,
                ),
            ],
          ),
          const SizedBox(height: 10),
          if (consumo == null || !consumo!.hayDatos)
            Text(T.sinDatosConsumo, style: tt.bodySmall)
          else ...[
            if (consumo!.cincoHoras != null)
              Medidor(T.ventana5h, consumo!.cincoHoras!),
            if (consumo!.cincoHoras != null && consumo!.semana != null)
              const SizedBox(height: 12),
            if (consumo!.semana != null) Medidor(T.semana, consumo!.semana!),
          ],
        ],
      ),
    );
  }
}

/// «hace 1 min» a partir de un instante; separado de `hace()` porque aquel trabaja con segundos desde 1970.
String haceDesde(DateTime t, {DateTime? ahora}) {
  final d = (ahora ?? DateTime.now()).difference(t);
  if (d.inMinutes < 1) return tr('hace un momento', 'just now');
  if (d.inMinutes < 60) {
    return tr('hace ${d.inMinutes} min', '${d.inMinutes} min ago');
  }
  if (d.inHours < 24) return tr('hace ${d.inHours} h', '${d.inHours} h ago');
  return tr('hace ${d.inDays} d', '${d.inDays} d ago');
}

class Medidor extends StatelessWidget {
  const Medidor(this.titulo, this.v, {super.key});

  final String titulo;
  final Ventana v;

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    // Una ventana ya vencida no vale: el porcentaje guardado es del período anterior.
    final vencida = v.renueva != null && v.renueva!.isBefore(DateTime.now());
    final pct = vencida ? 0.0 : v.pct;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Row(
          children: [
            Expanded(child: Text(titulo, style: tt.bodySmall)),
            Text(
              '${pct.round()}%',
              style: const TextStyle(
                fontWeight: FontWeight.w600,
                fontFamily: 'monospace',
              ),
            ),
          ],
        ),
        const SizedBox(height: 5),
        ClipRRect(
          borderRadius: BorderRadius.circular(4),
          child: LinearProgressIndicator(
            value: (pct / 100).clamp(0, 1),
            minHeight: 7,
            backgroundColor: C.line,
            color: colorDeUso(pct),
          ),
        ),
        if (v.renueva != null)
          Padding(
            padding: const EdgeInsets.only(top: 4),
            child: Text(T.seRenueva(enCuanto(v.renueva!)), style: tt.bodySmall),
          ),
      ],
    );
  }
}

class _FilaTrabajando extends StatelessWidget {
  const _FilaTrabajando({required this.sesion, required this.controlador});

  final Sesion sesion;
  final Controlador controlador;

  @override
  Widget build(BuildContext context) {
    final ctx = sesion.contexto;
    return Container(
      margin: const EdgeInsets.fromLTRB(14, 0, 14, 8),
      padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 10),
      decoration: BoxDecoration(
        color: C.surface,
        border: Border.all(color: C.line),
        borderRadius: BorderRadius.circular(10),
      ),
      child: Row(
        children: [
          Expanded(child: Text(sesion.rotulo, overflow: TextOverflow.ellipsis)),
          if (ctx != null)
            Text(
              '${T.contexto} $ctx%',
              style: Theme.of(context).textTheme.bodySmall,
            ),
        ],
      ),
    );
  }
}

class _Tokens extends StatelessWidget {
  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.fromLTRB(14, 8, 14, 0),
    child: Material(
      color: C.surface,
      shape: RoundedRectangleBorder(
        side: BorderSide(color: C.line),
        borderRadius: BorderRadius.circular(12),
      ),
      clipBehavior: Clip.antiAlias,
      child: ListTile(
        title: Text(T.costoTokens),
        subtitle: Text(
          T.costoTokensDetalle,
          style: Theme.of(context).textTheme.bodySmall,
        ),
        trailing: Etiqueta(T.enDesarrollo),
        onTap: () => Navigator.of(context).push(
          MaterialPageRoute<void>(
            builder: (_) => Scaffold(
              body: SafeArea(
                child: Pendiente(
                  titulo: T.costoTokens,
                  icono: Icons.toll_outlined,
                  etiqueta: T.enDesarrollo,
                  detalle: T.costoTokensPendiente,
                ),
              ),
            ),
          ),
        ),
      ),
    ),
  );
}
