import 'package:flutter/material.dart';

import '../api.dart';
import '../controlador.dart';
import '../indicador_actividad.dart';
import '../modelos.dart';
import '../modelos_orq.dart';
import '../textos.dart';
import '../theme.dart';
import 'orq_alta.dart';
import 'orq_detalle.dart';

/// «Opus», «Sonnet»… a partir de lo que guarda la PC (un alias o un id completo). Vacío si no hay.
String modeloCorto(String m) {
  final x = m.toLowerCase();
  for (final n in const ['opus', 'sonnet', 'haiku', 'fable']) {
    if (x.contains(n)) return '${n[0].toUpperCase()}${n.substring(1)}';
  }
  return m;
}

/// Última carpeta de una ruta.
String ultimaCarpeta(String ruta) =>
    ruta.split('/').where((p) => p.isNotEmpty).lastOrNull ?? ruta;

enum _Filtro { todos, trabajando, esperan }

/// La pestaña Orquestadores: cada uno con su estado, sus workers y lo que espera de la persona. Se actualiza sola con el
/// resto de la app (el controlador pide `/api/m/orch` junto con el estado).
class Orquestadores extends StatefulWidget {
  const Orquestadores({
    super.key,
    required this.api,
    required this.controlador,
    required this.alAbrirChat,
  });

  final Api api;
  final Controlador controlador;

  /// Abre la conversación con la sesión del orquestador.
  final void Function(Sesion) alAbrirChat;

  @override
  State<Orquestadores> createState() => _OrquestadoresState();
}

class _OrquestadoresState extends State<Orquestadores> {
  _Filtro _filtro = _Filtro.todos;

  void _abrir(Orq o) => Navigator.of(context).push(
    MaterialPageRoute<void>(
      builder: (_) => OrqDetalle(
        api: widget.api,
        controlador: widget.controlador,
        id: o.id,
        alAbrirChat: widget.alAbrirChat,
      ),
    ),
  );

  Future<void> _nuevo() async {
    final id = await Navigator.of(context).push<String>(
      MaterialPageRoute<String>(
        builder: (_) => OrqAlta(api: widget.api, controlador: widget.controlador),
      ),
    );
    final o = id == null ? null : widget.controlador.orqPorId(id);
    if (o != null && mounted) _abrir(o);
  }

  bool _pasa(Orq o) => switch (_filtro) {
    _Filtro.todos => true,
    _Filtro.trabajando => o.trabajando && o.viva,
    _Filtro.esperan => o.esperaOk,
  };

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    return ListenableBuilder(
      listenable: widget.controlador,
      builder: (context, _) {
        final todos = widget.controlador.orquestadores;
        final activos = todos.where((o) => o.viva).length;
        final visibles = todos.where(_pasa).toList();
        return Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Padding(
              padding: const EdgeInsets.fromLTRB(20, 20, 16, 8),
              child: Row(
                children: [
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(T.orqTitulo, style: tt.headlineSmall),
                        const SizedBox(height: 2),
                        Text(
                          T.orqResumen(activos, todos.length - activos),
                          style: tt.bodySmall,
                        ),
                      ],
                    ),
                  ),
                  IconButton.filled(
                    key: const Key('orq-nuevo'),
                    tooltip: T.orqNuevo,
                    onPressed: _nuevo,
                    icon: const Icon(Icons.add),
                    style: IconButton.styleFrom(
                      minimumSize: const Size(48, 48),
                      backgroundColor: C.accent,
                      foregroundColor: C.onAccent,
                      shape: RoundedRectangleBorder(
                        borderRadius: BorderRadius.circular(16),
                      ),
                    ),
                  ),
                ],
              ),
            ),
            Padding(
              padding: const EdgeInsets.fromLTRB(20, 8, 20, 12),
              child: Wrap(
                spacing: 8,
                children: [
                  for (final (f, t) in const [
                    (_Filtro.todos, T.orqTodos),
                    (_Filtro.trabajando, T.orqFiltroTrabajando),
                    (_Filtro.esperan, T.orqFiltroEsperan),
                  ])
                    ChoiceChip(
                      label: Text(t),
                      selected: _filtro == f,
                      showCheckmark: false,
                      onSelected: (_) => setState(() => _filtro = f),
                    ),
                ],
              ),
            ),
            Expanded(
              child: visibles.isEmpty
                  ? Center(
                      child: Padding(
                        padding: const EdgeInsets.all(32),
                        child: Text(
                          todos.isEmpty ? T.orqVacio : T.orqVacioFiltro,
                          textAlign: TextAlign.center,
                          style: tt.bodySmall,
                        ),
                      ),
                    )
                  : ListView.separated(
                      padding: const EdgeInsets.fromLTRB(16, 0, 16, 24),
                      itemCount: visibles.length,
                      separatorBuilder: (_, _) => const SizedBox(height: 12),
                      itemBuilder: (_, i) => TarjetaOrq(
                        orq: visibles[i],
                        cuentas: widget.controlador.cuentas,
                        alTocar: () => _abrir(visibles[i]),
                      ),
                    ),
            ),
          ],
        );
      },
    );
  }
}

/// El estado de un orquestador en una palabra y su color.
({String texto, Color color}) estadoDeOrq(Orq o) {
  if (!o.viva) return (texto: T.orqDetenido, color: C.mute);
  if (o.esperaOk) return (texto: T.orqEspera, color: C.warn);
  if (o.trabajando) return (texto: T.orqTrabajando, color: C.ok);
  return (texto: T.orqQuieto, color: C.mute);
}

/// Etiqueta redonda con un punto de color, como la del diseño.
class ChipEstado extends StatelessWidget {
  const ChipEstado({super.key, required this.texto, required this.color});

  final String texto;
  final Color color;

  @override
  Widget build(BuildContext context) => Container(
    padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 4),
    decoration: BoxDecoration(
      color: color.withValues(alpha: 0.16),
      borderRadius: BorderRadius.circular(999),
    ),
    child: Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        Container(
          width: 8,
          height: 8,
          decoration: BoxDecoration(color: color, shape: BoxShape.circle),
        ),
        const SizedBox(width: 6),
        Text(
          texto,
          style: TextStyle(color: color, fontSize: 12, fontWeight: FontWeight.w600),
        ),
      ],
    ),
  );
}

/// Un orquestador en la lista: quién es, cómo va y si espera algo de la persona.
class TarjetaOrq extends StatelessWidget {
  const TarjetaOrq({
    super.key,
    required this.orq,
    required this.cuentas,
    required this.alTocar,
  });

  final Orq orq;
  final List<Cuenta> cuentas;
  final VoidCallback alTocar;

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    final o = orq;
    final est = estadoDeOrq(o);
    final cuenta = cuentas.where((c) => c.nombre == o.cuenta).firstOrNull?.etiqueta ?? o.cuenta;
    final pasos = o.trabajadores.fold(0, (n, t) => n + t.pasos);
    final tope = o.trabajadores.fold(0, (n, t) => n + t.maxPasos);
    final avance = tope == 0 ? 0.0 : (pasos / tope).clamp(0.0, 1.0);
    final sub = [
      if (o.cwd.isNotEmpty) ultimaCarpeta(o.cwd),
      if (modeloCorto(o.modelo).isNotEmpty) modeloCorto(o.modelo),
      cuenta,
    ].join(' · ');
    return Material(
      color: o.viva ? C.surface : C.raised,
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(16),
        side: BorderSide(color: o.esperaOk ? C.warn : C.line),
      ),
      clipBehavior: Clip.antiAlias,
      child: InkWell(
        onTap: alTocar,
        child: Padding(
          padding: const EdgeInsets.fromLTRB(16, 14, 16, 14),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(o.nombre, style: tt.titleMedium),
                        const SizedBox(height: 2),
                        Text(sub, style: tt.bodySmall, overflow: TextOverflow.ellipsis),
                      ],
                    ),
                  ),
                  const SizedBox(width: 8),
                  ChipEstado(texto: est.texto, color: est.color),
                ],
              ),
              const SizedBox(height: 12),
              Row(
                children: [
                  _Dato(T.orqWorkers(o.trabajadores.length, o.limites.total)),
                  const SizedBox(width: 16),
                  _Dato(T.orqPasos(pasos)),
                  const Spacer(),
                  if (o.viva)
                    IndicadorActividad(
                      agentes: o.activos == 0 ? 1 : o.activos,
                      quieta: o.esperaOk || !o.trabajando,
                    ),
                ],
              ),
              if (tope > 0) ...[
                const SizedBox(height: 10),
                ClipRRect(
                  borderRadius: BorderRadius.circular(3),
                  child: LinearProgressIndicator(
                    value: avance,
                    minHeight: 6,
                    backgroundColor: C.line,
                    color: C.accent,
                  ),
                ),
              ],
              if (o.esperaOk) ...[
                const SizedBox(height: 10),
                Container(
                  width: double.infinity,
                  padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
                  decoration: BoxDecoration(
                    color: C.warn.withValues(alpha: 0.16),
                    borderRadius: BorderRadius.circular(10),
                  ),
                  child: Text(
                    T.orqAprobaciones(o.pendientes),
                    style: TextStyle(color: C.warn, fontSize: 13, fontWeight: FontWeight.w600),
                  ),
                ),
              ],
            ],
          ),
        ),
      ),
    );
  }
}

class _Dato extends StatelessWidget {
  const _Dato(this.texto);

  final String texto;

  @override
  Widget build(BuildContext context) =>
      Text(texto, style: const TextStyle(fontSize: 13, fontWeight: FontWeight.w600));
}
