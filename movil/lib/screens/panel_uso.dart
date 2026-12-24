import 'package:flutter/material.dart';

import '../idioma.dart';
import '../modelos.dart';
import '../textos.dart';
import '../theme.dart';
import 'consumo.dart';

/// Lo que se despliega bajo el título de una sesión: cuánto se llenó su contexto y cuánto lleva gastado la cuenta de los
/// límites de 5 horas y semanal, con cuándo se renuevan. Sirve para decidir si conviene mandar una tarea grande ahora.
class PanelUso extends StatelessWidget {
  const PanelUso({super.key, required this.sesion, this.consumo, this.ahora});

  final Sesion sesion;
  final ConsumoCuenta? consumo;

  /// Se fija en pruebas.
  final DateTime? ahora;

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    final c = consumo;
    final act = c?.actualizado;
    return Container(
      width: double.infinity,
      margin: const EdgeInsets.fromLTRB(14, 4, 14, 8),
      padding: const EdgeInsets.all(14),
      decoration: BoxDecoration(
        color: C.raised,
        borderRadius: BorderRadius.circular(10),
        border: Border.all(color: C.line),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          // El id distingue sesiones de igual nombre; seleccionable para copiarlo.
          Row(
            children: [
              Text(T.idSesion, style: tt.bodySmall),
              const Spacer(),
              SelectableText(sesion.id, style: tt.bodySmall),
            ],
          ),
          const SizedBox(height: 14),
          if (sesion.contexto != null) ...[
            Medidor(
              T.contextoSesion,
              Ventana(pct: sesion.contexto!.toDouble()),
            ),
            const SizedBox(height: 14),
          ],
          if (sesion.cache != null) ...[
            _FilaCache(sesion.cache!, ahora: ahora),
            const SizedBox(height: 14),
          ],
          if (c == null || !c.hayDatos)
            Text(T.usoSinDatos, style: tt.bodySmall)
          else ...[
            if (c.cincoHoras != null) Medidor(T.ventana5h, c.cincoHoras!),
            if (c.cincoHoras != null && c.semana != null)
              const SizedBox(height: 14),
            if (c.semana != null) Medidor(T.semana, c.semana!),
            if (act != null)
              Padding(
                padding: const EdgeInsets.only(top: 10),
                child: Text(
                  T.usoActualizado(
                    _hace((ahora ?? DateTime.now()).difference(act)),
                  ),
                  style: tt.bodySmall,
                ),
              ),
          ],
        ],
      ),
    );
  }

  static String _hace(Duration d) {
    if (d.inMinutes < 1) return tr('menos de 1 min', 'less than 1 min');
    if (d.inMinutes < 60) return '${d.inMinutes} min';
    if (d.inHours < 24) return '${d.inHours} h';
    return '${d.inDays} d';
  }
}

/// La caché con su cuenta regresiva: verde con margen, ámbar bajo los 10 minutos y gris una vez vencida.
class _FilaCache extends StatelessWidget {
  const _FilaCache(this.cache, {this.ahora});

  final CacheSesion cache;
  final DateTime? ahora;

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    final falta = cache.restante(ahora);
    final viva = falta > Duration.zero;
    final color = !viva
        ? C.mute
        : (falta < const Duration(minutes: 10) ? C.warn : C.ok);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Row(
          children: [
            Expanded(child: Text(T.cacheTitulo, style: tt.bodySmall)),
            Container(
              width: 8,
              height: 8,
              decoration: BoxDecoration(color: color, shape: BoxShape.circle),
            ),
          ],
        ),
        const SizedBox(height: 4),
        Text(
          viva
              ? T.cacheViva(
                  enCuanto(cache.vence, ahora: ahora),
                  _miles(cache.tokens),
                )
              : T.cacheVencida,
          style: TextStyle(color: color, fontWeight: FontWeight.w600),
        ),
        if (viva) Text(T.cacheAyuda, style: tt.bodySmall),
      ],
    );
  }

  static String _miles(int n) => n >= 1000 ? '${(n / 1000).round()} mil' : '$n';
}
