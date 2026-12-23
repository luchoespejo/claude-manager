import 'package:flutter/material.dart';

import '../api.dart';
import '../controlador.dart';
import '../modelos.dart';
import '../modelos_orq.dart';
import '../textos.dart';
import '../theme.dart';
import '../widgets.dart';
import 'orq_borrar.dart';
import 'orq_limites.dart';
import 'orquestadores.dart';
import 'sesion_git.dart';

/// Un orquestador por dentro: lo que espera de la persona (permisos de workers), cómo va cada área, sus workers y los
/// runs listos para aplicar. Desde acá se habla con él, se lo para, se ajustan sus límites o se lo borra.
class OrqDetalle extends StatefulWidget {
  const OrqDetalle({
    super.key,
    required this.api,
    required this.controlador,
    required this.id,
    required this.alAbrirChat,
  });

  final Api api;
  final Controlador controlador;
  final String id;
  final void Function(Sesion) alAbrirChat;

  @override
  State<OrqDetalle> createState() => _OrqDetalleState();
}

class _OrqDetalleState extends State<OrqDetalle> {
  bool _ocupado = false;

  Controlador get _c => widget.controlador;

  void _mensaje(String texto) =>
      ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(texto)));

  /// Corre una acción del servidor: bloquea los botones mientras tanto y muestra el error si falla. No pedir la huella
  /// no es un error, solo no se hace.
  Future<void> _hacer(Future<void> Function() accion) async {
    if (_ocupado) return;
    setState(() => _ocupado = true);
    try {
      await accion();
    } on SinConfirmar {
      _mensaje(T.orqSinConfirmar);
    } on ApiError catch (e) {
      _mensaje(e.message);
    } catch (e) {
      _mensaje(textoDeError(e));
    } finally {
      if (mounted) setState(() => _ocupado = false);
    }
  }

  void _chat(Orq o) {
    final s = _c.sesionPorId(o.id);
    if (s != null) widget.alAbrirChat(s);
  }

  Future<void> _borrar(Orq o) async {
    if (await confirmarBorrarOrq(context, _c, o) && mounted) Navigator.of(context).pop();
  }

  Future<void> _limites(Orq o) => showModalBottomSheet<void>(
    context: context,
    backgroundColor: C.surface,
    isScrollControlled: true,
    builder: (_) => HojaLimitesOrq(orq: o, controlador: _c),
  );

  void _diff(String titulo, String ruta) => Navigator.of(context).push(
    MaterialPageRoute<void>(
      builder: (_) => VistaDiff(api: widget.api, titulo: titulo, ruta: ruta),
    ),
  );

  Future<void> _parar(Orq o) async {
    if (!await confirmarAccion(
      context,
      titulo: T.orqConfirmarParar,
      detalle: T.orqConfirmarPararDetalle(o.activos),
      accion: T.orqPararTodo,
    )) {
      return;
    }
    await _hacer(() async {
      final n = await _c.pararOrq(o.id);
      _mensaje(T.orqParados(n));
    });
  }

  Future<void> _aplicar(RunOrq r) async {
    if (!await confirmarAccion(
      context,
      titulo: T.orqConfirmarAplicar,
      detalle: T.orqConfirmarAplicarDetalle,
      accion: T.orqAplicar,
      destructiva: false,
    )) {
      return;
    }
    await _hacer(() => _c.aplicarRun(r.id));
  }

  Future<void> _entregar(RunOrq r) async {
    final nombre = await showDialog<String>(context: context, builder: (_) => const _PedirRama());
    if (nombre == null) return;
    await _hacer(() async {
      final rama = await _c.entregarRun(r.id, nombre.trim());
      _mensaje(T.orqRamaLista(rama));
    });
  }

  Future<void> _descartarRun(RunOrq r) async {
    if (!await confirmarAccion(
      context,
      titulo: T.orqConfirmarDescartarRun,
      detalle: T.orqConfirmarDescartarRunDetalle,
      accion: T.orqDescartar,
    )) {
      return;
    }
    await _hacer(() => _c.descartarRun(r.id));
  }

  void _worker(TrabajadorOrq t) => showModalBottomSheet<void>(
    context: context,
    backgroundColor: C.surface,
    isScrollControlled: true,
    builder: (hoja) => _HojaWorker(
      worker: t,
      alDiff: t.tieneWorktree
          ? () {
              Navigator.of(hoja).pop();
              _diff(t.nombre, '/api/jobs/${t.id}/diff');
            }
          : null,
      alCancelar: t.activo
          ? () async {
              Navigator.of(hoja).pop();
              if (!mounted) return;
              if (await confirmarAccion(
                context,
                titulo: T.orqConfirmarCancelarWorker(t.nombre),
                detalle: T.orqConfirmarCancelarWorkerDetalle,
                accion: T.orqCancelarWorker,
              )) {
                await _hacer(() => _c.cancelarWorker(t.id));
              }
            }
          : null,
      alDescartar: t.suelto
          ? () async {
              Navigator.of(hoja).pop();
              if (!mounted) return;
              if (await confirmarAccion(
                context,
                titulo: T.orqConfirmarDescartarWorker(t.nombre),
                detalle: T.orqConfirmarDescartarWorkerDetalle,
                accion: T.orqDescartarWorker,
              )) {
                await _hacer(() => _c.descartarWorker(t.id));
              }
            }
          : null,
    ),
  );

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    return Scaffold(
      body: SafeArea(
        child: ListenableBuilder(
          listenable: _c,
          builder: (context, _) {
            final o = _c.orqPorId(widget.id);
            if (o == null && _c.estado == null) {
              // Todavía no llegó nada de la PC: «borrado» sería mentira, solo no se sabe.
              return Column(
                children: [
                  _Cabecera(titulo: T.orqTitulo, menu: null),
                  const Expanded(child: Center(child: CircularProgressIndicator(strokeWidth: 2))),
                ],
              );
            }
            if (o == null) {
              return Column(
                children: [
                  _Cabecera(titulo: T.orqTitulo, menu: null),
                  Expanded(child: Center(child: Text(T.orqBorrado, style: tt.bodySmall))),
                ],
              );
            }
            final est = estadoDeOrq(o);
            final pasos = o.trabajadores.fold(0, (n, t) => n + t.pasos);
            final pct = _c.consumo[o.cuenta]?.cincoHoras?.pct.round();
            final primera = o.aprobaciones.firstOrNull;
            return Column(
              children: [
                _Cabecera(
                  titulo: o.nombre,
                  menu: PopupMenuButton<String>(
                    tooltip: T.orqMenu,
                    onSelected: (v) => v == 'limites' ? _limites(o) : _borrar(o),
                    itemBuilder: (_) => const [
                      PopupMenuItem(value: 'limites', child: Text(T.orqLimites)),
                      PopupMenuItem(value: 'borrar', child: Text(T.orqBorrar)),
                    ],
                  ),
                ),
                Expanded(
                  child: ListView(
                    padding: const EdgeInsets.fromLTRB(16, 0, 16, 24),
                    children: [
                      Padding(
                        padding: const EdgeInsets.fromLTRB(4, 0, 4, 12),
                        child: Row(
                          children: [
                            ChipEstado(texto: est.texto, color: est.color),
                            const SizedBox(width: 10),
                            Expanded(
                              child: Text(
                                [
                                  T.orqWorkers(o.trabajadores.length, o.limites.total),
                                  T.orqPasos(pasos),
                                  if (pct != null) T.orqVentana(pct),
                                ].join(' · '),
                                style: tt.bodySmall,
                              ),
                            ),
                          ],
                        ),
                      ),
                      _TarjetaSigue(sigue: queSigue(o)),
                      const SizedBox(height: 12),
                      FilledButton.icon(
                        key: const Key('orq-hablar'),
                        onPressed: _c.sesionPorId(o.id) == null ? null : () => _chat(o),
                        icon: const Icon(Icons.chat_bubble_outline, size: 18),
                        label: const Text(T.orqHablar),
                        style: FilledButton.styleFrom(minimumSize: const Size.fromHeight(48)),
                      ),
                      if (primera != null) ...[
                        const SizedBox(height: 16),
                        _TarjetaAprobacion(
                          worker: primera.worker,
                          aprobacion: primera.aprobacion,
                          restantes: o.aprobaciones.length - 1,
                          ocupado: _ocupado,
                          alResponder: (permitir, {siempre = false}) => _hacer(
                            () => _c.responderWorker(
                              primera.worker,
                              primera.aprobacion,
                              permitir,
                              siempre: siempre,
                            ),
                          ),
                        ),
                      ],
                      const SizedBox(height: 12),
                      OutlinedButton.icon(
                        key: const Key('orq-parar'),
                        onPressed: o.activos == 0 || _ocupado ? null : () => _parar(o),
                        icon: Icon(Icons.stop_circle_outlined, size: 18, color: o.activos == 0 ? null : C.bad),
                        label: const Text(T.orqPararTodo),
                        style: OutlinedButton.styleFrom(minimumSize: const Size.fromHeight(46)),
                      ),
                      if (o.roles.isNotEmpty) ...[
                        const _Seccion(T.orqPorArea),
                        _PorArea(orq: o),
                      ],
                      const _Seccion(T.orqWorkersTitulo),
                      if (o.trabajadores.isEmpty)
                        Padding(
                          padding: const EdgeInsets.all(4),
                          child: Text(T.orqSinWorkers, style: tt.bodySmall),
                        )
                      else
                        for (final t in o.trabajadores)
                          Padding(
                            padding: const EdgeInsets.only(bottom: 10),
                            child: _FilaWorker(worker: t, alTocar: () => _worker(t)),
                          ),
                      if (o.runs.isNotEmpty) ...[
                        const _Seccion(T.orqRuns),
                        for (final r in o.runs)
                          Padding(
                            padding: const EdgeInsets.only(bottom: 10),
                            child: _TarjetaRun(
                              run: r,
                              ocupado: _ocupado,
                              alEntregar: () => _entregar(r),
                              alAplicar: () => _aplicar(r),
                              alDescartar: () => _descartarRun(r),
                              alDiff: () => _diff(ultimaCarpeta(r.repo), '/api/runs/${r.id}/diff'),
                            ),
                          ),
                        Padding(
                          padding: const EdgeInsets.all(4),
                          child: Text(T.orqRunsNota, style: tt.bodySmall),
                        ),
                      ],
                    ],
                  ),
                ),
              ],
            );
          },
        ),
      ),
    );
  }
}

class _Cabecera extends StatelessWidget {
  const _Cabecera({required this.titulo, required this.menu});

  final String titulo;
  final Widget? menu;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.fromLTRB(4, 6, 8, 6),
    child: Row(
      children: [
        IconButton(
          tooltip: T.volver,
          onPressed: () => Navigator.of(context).maybePop(),
          icon: const Icon(Icons.arrow_back),
          constraints: const BoxConstraints(minWidth: 44, minHeight: 44),
        ),
        Expanded(
          child: Text(
            titulo,
            overflow: TextOverflow.ellipsis,
            style: Theme.of(context).textTheme.titleLarge,
          ),
        ),
        ?menu,
      ],
    ),
  );
}

class _Seccion extends StatelessWidget {
  const _Seccion(this.texto);

  final String texto;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.fromLTRB(4, 22, 4, 10),
    child: Text(texto, style: Theme.of(context).textTheme.titleMedium),
  );
}

/// El pedido de permiso de un worker, con el comando completo a la vista. Las aprobaciones llegan de a una: al contestar
/// aparece la siguiente, y el contador dice cuántas esperan detrás.
class _TarjetaAprobacion extends StatelessWidget {
  const _TarjetaAprobacion({
    required this.worker,
    required this.aprobacion,
    required this.restantes,
    required this.ocupado,
    required this.alResponder,
  });

  final TrabajadorOrq worker;
  final AprobacionOrq aprobacion;
  final int restantes;
  final bool ocupado;
  final void Function(bool permitir, {bool siempre}) alResponder;

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    return Container(
      key: const Key('orq-aprobacion'),
      padding: const EdgeInsets.all(16),
      decoration: BoxDecoration(
        color: C.warn.withValues(alpha: 0.10),
        borderRadius: BorderRadius.circular(16),
        border: Border.all(color: C.warn),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text(T.orqPidePermiso(worker.nombre), style: tt.titleSmall),
          const SizedBox(height: 4),
          Text(
            aprobacion.herramienta == 'Bash' ? T.orqEjecutarComando : aprobacion.herramienta,
            style: tt.bodySmall,
          ),
          const SizedBox(height: 8),
          Container(
            width: double.infinity,
            padding: const EdgeInsets.all(10),
            decoration: BoxDecoration(
              color: C.bg,
              borderRadius: BorderRadius.circular(10),
              border: Border.all(color: C.line),
            ),
            child: SelectableText(
              aprobacion.resumen.replaceFirst(RegExp(r'^Bash '), ''),
              style: mono,
            ),
          ),
          const SizedBox(height: 14),
          Row(
            children: [
              Expanded(
                child: FilledButton(
                  key: const Key('orq-permitir'),
                  onPressed: ocupado ? null : () => alResponder(true),
                  child: const Text(T.permitir),
                ),
              ),
              const SizedBox(width: 10),
              Expanded(
                child: OutlinedButton(
                  key: const Key('orq-denegar'),
                  onPressed: ocupado ? null : () => alResponder(false),
                  child: const Text(T.orqDenegar),
                ),
              ),
            ],
          ),
          if (aprobacion.sePuedeSiempre) ...[
            const SizedBox(height: 4),
            TextButton(
              key: const Key('orq-siempre'),
              onPressed: ocupado ? null : () => alResponder(true, siempre: true),
              child: const Text(T.orqSiempre),
            ),
          ],
          Text(
            [
              if (aprobacion.sePuedeSiempre) T.orqSiempreNota,
              if (restantes > 0) T.orqMasEnEspera(restantes),
            ].join(' '),
            style: tt.bodySmall,
          ),
        ],
      ),
    );
  }
}

/// Un área (rol) con el estado de su worker más reciente, o «Sin asignar» si todavía no tiene.
class _PorArea extends StatelessWidget {
  const _PorArea({required this.orq});

  final Orq orq;

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    return Container(
      decoration: BoxDecoration(
        color: C.surface,
        borderRadius: BorderRadius.circular(14),
        border: Border.all(color: C.line),
      ),
      child: Column(
        children: [
          for (final (i, rol) in orq.roles.indexed)
            Builder(
              builder: (_) {
                final t = orq.trabajadores.where((w) => w.rol == rol).lastOrNull;
                final texto = t == null
                    ? T.orqSinAsignar
                    : T.orqEstadoWorker(t.estado, espera: t.espera);
                final color = t == null
                    ? C.mute
                    : t.espera
                    ? C.warn
                    : t.estado == 'failed' || t.estado == 'timeout'
                    ? C.bad
                    : t.activo
                    ? C.ok
                    : C.mute;
                return Container(
                  padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 12),
                  decoration: BoxDecoration(
                    border: i == 0 ? null : Border(top: BorderSide(color: C.line)),
                  ),
                  child: Row(
                    children: [
                      Expanded(child: Text(rol, style: tt.bodyMedium)),
                      Text(
                        texto,
                        style: TextStyle(color: color, fontSize: 13, fontWeight: FontWeight.w600),
                      ),
                    ],
                  ),
                );
              },
            ),
        ],
      ),
    );
  }
}

({String texto, Color color}) _estadoWorker(TrabajadorOrq t) {
  final texto = T.orqEstadoWorker(t.estado, espera: t.espera);
  if (t.espera) return (texto: texto, color: C.warn);
  if (t.estado == 'failed' || t.estado == 'timeout' || t.estado == 'interrupted') {
    return (texto: texto, color: C.bad);
  }
  if (t.activo) return (texto: texto, color: C.ok);
  return (texto: texto, color: C.mute);
}

class _FilaWorker extends StatelessWidget {
  const _FilaWorker({required this.worker, required this.alTocar});

  final TrabajadorOrq worker;
  final VoidCallback alTocar;

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    final t = worker;
    final est = _estadoWorker(t);
    final linea = [
      if (t.activo && t.herramienta.isNotEmpty) T.orqUsando(t.herramienta),
      if (modeloCorto(t.modelo).isNotEmpty) modeloCorto(t.modelo),
      T.orqPasosDe(t.pasos, t.maxPasos),
      if (t.rama.isNotEmpty && !t.activo) t.rama,
    ].join(' · ');
    return Material(
      color: C.surface,
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(14),
        side: BorderSide(color: t.espera ? C.warn : C.line),
      ),
      clipBehavior: Clip.antiAlias,
      child: InkWell(
        onTap: alTocar,
        child: Padding(
          padding: const EdgeInsets.fromLTRB(14, 12, 14, 12),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Row(
                children: [
                  Expanded(child: Text(t.nombre, style: tt.titleSmall, overflow: TextOverflow.ellipsis)),
                  const SizedBox(width: 8),
                  ChipEstado(texto: est.texto, color: est.color),
                ],
              ),
              if (t.rol.isNotEmpty) ...[
                const SizedBox(height: 2),
                Text(t.rol, style: tt.bodySmall),
              ],
              const SizedBox(height: 6),
              Text(linea, style: tt.bodySmall, maxLines: 2, overflow: TextOverflow.ellipsis),
            ],
          ),
        ),
      ),
    );
  }
}

class _TarjetaRun extends StatelessWidget {
  const _TarjetaRun({
    required this.run,
    required this.ocupado,
    required this.alEntregar,
    required this.alAplicar,
    required this.alDescartar,
    required this.alDiff,
  });

  final RunOrq run;
  final bool ocupado;
  final VoidCallback alEntregar;
  final VoidCallback alAplicar;
  final VoidCallback alDescartar;
  final VoidCallback alDiff;

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    return Container(
      key: Key('orq-run-${run.id}'),
      padding: const EdgeInsets.all(14),
      decoration: BoxDecoration(
        color: C.surface,
        borderRadius: BorderRadius.circular(14),
        border: Border.all(color: C.line),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text(ultimaCarpeta(run.repo), style: tt.titleSmall),
          const SizedBox(height: 2),
          Text(
            [T.orqArchivos(run.archivos.length), run.rama].where((x) => x.isNotEmpty).join(' · '),
            style: tt.bodySmall,
            overflow: TextOverflow.ellipsis,
          ),
          const SizedBox(height: 12),
          Row(
            children: [
              Expanded(
                child: FilledButton(
                  key: const Key('orq-entregar'),
                  onPressed: ocupado ? null : alEntregar,
                  child: const Text(T.orqEntregar),
                ),
              ),
              const SizedBox(width: 10),
              Expanded(
                child: OutlinedButton(
                  key: const Key('orq-descartar-run'),
                  onPressed: ocupado ? null : alDescartar,
                  child: const Text(T.orqDescartar),
                ),
              ),
            ],
          ),
          Wrap(
            children: [
              TextButton(onPressed: alDiff, child: const Text(T.orqVerDiff)),
              TextButton(
                key: const Key('orq-aplicar'),
                onPressed: ocupado ? null : alAplicar,
                child: const Text(T.orqAplicarAMiRama),
              ),
            ],
          ),
        ],
      ),
    );
  }
}

class _HojaWorker extends StatelessWidget {
  const _HojaWorker({
    required this.worker,
    this.alDiff,
    this.alCancelar,
    this.alDescartar,
  });

  final TrabajadorOrq worker;
  final VoidCallback? alDiff;
  final VoidCallback? alCancelar;
  final VoidCallback? alDescartar;

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    final t = worker;
    final texto = t.error.isNotEmpty ? t.error : t.resultado;
    return SafeArea(
      child: ConstrainedBox(
        constraints: BoxConstraints(maxHeight: MediaQuery.sizeOf(context).height * 0.8),
        child: ListView(
          shrinkWrap: true,
          padding: const EdgeInsets.fromLTRB(20, 16, 20, 16),
          children: [
            Text(t.nombre, style: tt.titleMedium),
            const SizedBox(height: 4),
            Text(
              [
                if (t.rol.isNotEmpty) t.rol,
                if (modeloCorto(t.modelo).isNotEmpty) modeloCorto(t.modelo),
                T.orqPasosDe(t.pasos, t.maxPasos),
                T.orqArchivos(t.archivos),
              ].join(' · '),
              style: tt.bodySmall,
            ),
            const SizedBox(height: 14),
            Text(T.orqResultado, style: tt.bodySmall),
            const SizedBox(height: 4),
            Text(texto.isEmpty ? T.orqSinResultado : texto, style: tt.bodyMedium),
            const SizedBox(height: 16),
            Wrap(
              spacing: 10,
              runSpacing: 8,
              children: [
                if (alDiff != null)
                  OutlinedButton(onPressed: alDiff, child: const Text(T.orqVerDiff)),
                if (alCancelar != null)
                  OutlinedButton(onPressed: alCancelar, child: const Text(T.orqCancelarWorker)),
                if (alDescartar != null)
                  OutlinedButton(onPressed: alDescartar, child: const Text(T.orqDescartarWorker)),
              ],
            ),
          ],
        ),
      ),
    );
  }
}

/// Pide el nombre de la rama donde queda el run. Vacío es válido: queda el nombre automático.
class _PedirRama extends StatefulWidget {
  const _PedirRama();

  @override
  State<_PedirRama> createState() => _PedirRamaState();
}

class _PedirRamaState extends State<_PedirRama> {
  final _c = TextEditingController();

  @override
  void dispose() {
    _c.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => AlertDialog(
    title: const Text(T.orqEntregarTitulo),
    content: Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(T.orqEntregarDetalle, style: Theme.of(context).textTheme.bodySmall),
        const SizedBox(height: 12),
        TextField(
          key: const Key('orq-rama-nombre'),
          controller: _c,
          autofocus: true,
          autocorrect: false,
          decoration: const InputDecoration(hintText: T.orqEntregarHint),
        ),
      ],
    ),
    actions: [
      TextButton(onPressed: () => Navigator.of(context).pop(), child: const Text(T.cancelar)),
      TextButton(
        key: const Key('orq-rama-ok'),
        onPressed: () => Navigator.of(context).pop(_c.text),
        child: const Text(T.orqEntregar),
      ),
    ],
  );
}

/// Qué toca ahora, arriba de todo: el estado dice cómo está el orquestador, esto dice qué hacer (o que no hace falta nada).
class _TarjetaSigue extends StatelessWidget {
  const _TarjetaSigue({required this.sigue});

  final QueSigue sigue;

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    return Container(
      key: const Key('orq-sigue'),
      padding: const EdgeInsets.fromLTRB(14, 12, 14, 12),
      decoration: BoxDecoration(
        color: C.surface,
        borderRadius: BorderRadius.circular(14),
        border: Border.all(color: sigue.urgente ? C.warn : C.line),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text(T.sigueTitulo, style: tt.labelSmall),
          const SizedBox(height: 2),
          Text(sigue.titulo, style: tt.titleSmall),
          const SizedBox(height: 4),
          Text(sigue.detalle, style: tt.bodySmall),
        ],
      ),
    );
  }
}
