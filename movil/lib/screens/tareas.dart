import 'package:flutter/material.dart';

import '../api.dart';
import '../controlador.dart';
import '../modelos.dart';
import '../textos.dart';
import '../theme.dart';

enum _Filtro { pendientes, hechas, todas }

/// Pestaña «Tareas»: la lista simple del workspace de la sesión, la misma que muestra la PC. Agregar, tildar, editar (tocar
/// el texto) y borrar. Cada cambio se manda a la PC y se vuelve a pedir el estado, así lo que se ve es siempre lo que
/// tiene la PC.
class PestanaTareas extends StatefulWidget {
  const PestanaTareas({
    super.key,
    required this.controlador,
    required this.workspaceId,
  });

  final Controlador controlador;
  final String workspaceId;

  @override
  State<PestanaTareas> createState() => _PestanaTareasState();
}

class _PestanaTareasState extends State<PestanaTareas> {
  final _nueva = TextEditingController();
  _Filtro _filtro = _Filtro.pendientes;

  Api get _api => widget.controlador.api;

  @override
  void dispose() {
    _nueva.dispose();
    super.dispose();
  }

  /// Corre un cambio y refresca. Si falla avisa y no pierde lo escrito.
  Future<bool> _hacer(Future<dynamic> Function() cambio) async {
    try {
      await cambio();
      await widget.controlador.refrescar();
      return true;
    } catch (_) {
      if (mounted) {
        ScaffoldMessenger.of(context)
            .showSnackBar(const SnackBar(content: Text(T.tareaNoSePudo)));
      }
      return false;
    }
  }

  Future<void> _agregar() async {
    final texto = _nueva.text.trim();
    if (texto.isEmpty) return;
    final ok = await _hacer(
      () => _api.enviar('POST', '/api/tasks', {
        'workspace': widget.workspaceId,
        'text': texto,
      }),
    );
    if (ok) _nueva.clear();
  }

  Future<void> _editar(Tarea t) async {
    final nuevo = await showDialog<String>(
      context: context,
      builder: (_) => _PedirTexto(inicial: t.texto),
    );
    if (nuevo == null || nuevo.trim().isEmpty || nuevo.trim() == t.texto) {
      return;
    }
    await _hacer(
      () => _api.enviar('PATCH', '/api/tasks/${t.id}', {'text': nuevo.trim()}),
    );
  }

  /// Borra al toque y ofrece deshacer, en vez de preguntar antes: una lista de tareas se limpia rápido y un diálogo por
  /// cada una estorba. Deshacer vuelve a crear la tarea (el servidor no tiene «restaurar»), así que queda al final de la
  /// lista con otro id; el texto y el estado de hecha se conservan.
  Future<void> _borrar(Tarea t) async {
    final mensajes = ScaffoldMessenger.of(context);
    if (!await _hacer(() => _api.enviar('DELETE', '/api/tasks/${t.id}'))) return;
    mensajes
      ..hideCurrentSnackBar()
      ..showSnackBar(
        SnackBar(
          content: const Text(T.tareaBorrada),
          action: SnackBarAction(
            label: T.deshacer,
            onPressed: () => _recrear(t),
          ),
        ),
      );
  }

  Future<void> _recrear(Tarea t) => _hacer(() async {
    final r = await _api.enviar('POST', '/api/tasks', {
      'workspace': t.workspace,
      'text': t.texto,
    });
    final id = r is Map ? r['id'] : null;
    if (t.hecha && id != null) {
      await _api.enviar('PATCH', '/api/tasks/$id', {'done': true});
    }
  });

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: widget.controlador,
    builder: (context, _) {
      final tt = Theme.of(context).textTheme;
      final todas = [
        for (final t in widget.controlador.estado?.tareas ?? const <Tarea>[])
          if (t.workspace == widget.workspaceId) t,
      ];
      final pendientes = todas.where((t) => !t.hecha).length;
      final vistas = switch (_filtro) {
        _Filtro.pendientes => todas.where((t) => !t.hecha).toList(),
        _Filtro.hechas => todas.where((t) => t.hecha).toList(),
        _Filtro.todas => todas,
      };
      return Column(
        children: [
          Padding(
            padding: const EdgeInsets.fromLTRB(14, 10, 8, 0),
            child: Row(
              children: [
                Expanded(
                  child: TextField(
                    key: const Key('tarea-nueva'),
                    controller: _nueva,
                    maxLength: 200,
                    textInputAction: TextInputAction.done,
                    onSubmitted: (_) => _agregar(),
                    decoration: const InputDecoration(
                      hintText: T.tareaHint,
                      counterText: '',
                    ),
                  ),
                ),
                IconButton(
                  key: const Key('tarea-agregar'),
                  tooltip: T.tareaAgregar,
                  onPressed: _agregar,
                  icon: Icon(Icons.add_circle_outline, color: C.accent),
                  constraints: const BoxConstraints(
                    minWidth: 48,
                    minHeight: 48,
                  ),
                ),
              ],
            ),
          ),
          Padding(
            padding: const EdgeInsets.fromLTRB(14, 4, 14, 0),
            child: Row(
              children: [
                for (final (f, nombre) in [
                  (_Filtro.pendientes, T.tareasPendientes),
                  (_Filtro.hechas, T.tareasHechas),
                  (_Filtro.todas, T.tareasTodas),
                ])
                  Padding(
                    padding: const EdgeInsets.only(right: 6),
                    child: ChoiceChip(
                      label: Text(nombre, style: const TextStyle(fontSize: 12)),
                      selected: _filtro == f,
                      onSelected: (_) => setState(() => _filtro = f),
                    ),
                  ),
                const Spacer(),
                Text(T.tareasPendientesN(pendientes), style: tt.bodySmall),
              ],
            ),
          ),
          Expanded(
            child: vistas.isEmpty
                ? Center(
                    child: Text(
                      todas.isEmpty ? T.tareasVacias : T.tareasSinFiltro,
                      style: tt.bodySmall,
                    ),
                  )
                : ListView(
                    padding: const EdgeInsets.fromLTRB(6, 4, 6, 12),
                    children: [for (final t in vistas) _fila(t, tt)],
                  ),
          ),
        ],
      );
    },
  );

  Widget _fila(Tarea t, TextTheme tt) => Row(
    key: Key('tarea-${t.id}'),
    children: [
      Checkbox(
        value: t.hecha,
        onChanged: (v) => _hacer(
          () =>
              _api.enviar('PATCH', '/api/tasks/${t.id}', {'done': v ?? false}),
        ),
      ),
      Expanded(
        child: InkWell(
          onTap: () => _editar(t),
          child: Padding(
            padding: const EdgeInsets.symmetric(vertical: 10),
            child: _TextoTarea(t.texto, hecha: t.hecha),
          ),
        ),
      ),
      IconButton(
        tooltip: T.tareaBorrar,
        icon: Icon(Icons.close, size: 18, color: C.mute),
        constraints: const BoxConstraints(minWidth: 48, minHeight: 48),
        onPressed: () => _borrar(t),
      ),
    ],
  );
}

/// El texto de la tarea con las #etiquetas resaltadas, como en la PC. Tachado si ya está hecha.
class _TextoTarea extends StatelessWidget {
  const _TextoTarea(this.texto, {required this.hecha});

  final String texto;
  final bool hecha;

  @override
  Widget build(BuildContext context) {
    final base = Theme.of(context).textTheme.bodyMedium!.copyWith(
      color: hecha ? C.mute : null,
      decoration: hecha ? TextDecoration.lineThrough : null,
    );
    final partes = <InlineSpan>[];
    for (final p in texto.split(RegExp(r'(?=\s)|(?<=\s)'))) {
      final etiqueta = p.startsWith('#') && p.length > 1;
      partes.add(
        TextSpan(
          text: p,
          style: etiqueta ? base.copyWith(color: C.accent) : null,
        ),
      );
    }
    return Text.rich(TextSpan(style: base, children: partes));
  }
}

class _PedirTexto extends StatefulWidget {
  const _PedirTexto({required this.inicial});

  final String inicial;

  @override
  State<_PedirTexto> createState() => _PedirTextoState();
}

class _PedirTextoState extends State<_PedirTexto> {
  late final _c = TextEditingController(text: widget.inicial);

  @override
  void dispose() {
    _c.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => AlertDialog(
    title: const Text(T.tareaEditar),
    content: TextField(
      key: const Key('tarea-editar'),
      controller: _c,
      autofocus: true,
      maxLength: 200,
      minLines: 1,
      maxLines: 4,
    ),
    actions: [
      TextButton(
        onPressed: () => Navigator.of(context).pop(),
        child: const Text(T.cancelar),
      ),
      TextButton(
        onPressed: () => Navigator.of(context).pop(_c.text),
        child: const Text(T.guardar),
      ),
    ],
  );
}
