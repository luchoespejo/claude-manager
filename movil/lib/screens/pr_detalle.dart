import 'package:flutter/material.dart';

import '../api.dart';
import '../controlador.dart';
import '../enlaces.dart';
import '../modelos.dart';
import '../prs.dart';
import '../textos.dart';
import '../theme.dart';
import '../widgets.dart';
import 'prs.dart';

/// Detalle de un PR: estado, descripción y diff, y lo que se puede hacer desde el teléfono: aprobar, pedir cambios,
/// comentar, mergear y mandarlo a revisar con un revisor de la PC. Todo lo que publica en GitHub pasa antes por una
/// confirmación que muestra la acción exacta. Devuelve true al salir si algo cambió en GitHub, para que la lista se
/// actualice.
class DetallePr extends StatefulWidget {
  const DetallePr({
    super.key,
    required this.api,
    required this.controlador,
    required this.pr,
    this.revisores = const [],
    this.alRevisar,
  });

  final Api api;
  final Controlador controlador;
  final Pr pr;
  final List<RevisorPr> revisores;
  final Future<void> Function(PedidoRevision pedido)? alRevisar;

  /// Hasta dónde se dibuja el diff: uno enorme traba el teléfono y el resto está en GitHub.
  static const diffMax = 60000;

  @override
  State<DetallePr> createState() => _DetallePrState();
}

class _DetallePrState extends State<DetallePr> {
  String? _cuerpo;
  String? _diff;
  String _error = '';
  bool _enviando = false;
  bool _cambio = false;

  Pr get _pr => widget.pr;

  @override
  void initState() {
    super.initState();
    _cargar();
  }

  Future<void> _cargar() async {
    setState(() => _error = '');
    try {
      final j = await widget.api.obtener(_pr.ruta) as Map<String, dynamic>;
      if (!mounted) return;
      final pr = (j['pr'] as Map<String, dynamic>?) ?? const {};
      final diffError = (j['diffError'] ?? '') as String;
      setState(() {
        _cuerpo = (pr['body'] ?? '') as String;
        _diff = diffError.isNotEmpty ? null : (j['diff'] ?? '') as String;
        if (diffError.isNotEmpty) _error = diffError;
      });
    } catch (e) {
      if (mounted) setState(() => _error = textoDeError(e));
    }
  }

  List<RevisorPr> get _revisores => widget.revisores.isEmpty
      ? const [RevisorPr(nombre: 'Revisión estándar', skill: '/review-pr')]
      : widget.revisores;

  Future<void> _publicar(
    String ruta,
    Map<String, dynamic> cuerpo,
    String listo,
  ) async {
    final mensajes = ScaffoldMessenger.of(context);
    setState(() => _enviando = true);
    try {
      await widget.api.enviar('POST', '${_pr.ruta}/$ruta', cuerpo);
      _cambio = true;
      mensajes.showSnackBar(SnackBar(content: Text(listo)));
    } catch (e) {
      mensajes.showSnackBar(SnackBar(content: Text(textoDeError(e))));
    } finally {
      if (mounted) setState(() => _enviando = false);
    }
  }

  /// Aprobar (texto opcional), pedir cambios o comentar (texto obligatorio). El diálogo es la confirmación: muestra qué
  /// se publica y con qué texto.
  Future<void> _revision(String evento) async {
    if (_pr.mio && evento != 'comment') {
      ScaffoldMessenger.of(context)
          .showSnackBar(const SnackBar(content: Text(T.prsTuyo)));
      return;
    }
    final (titulo, etiqueta, obligatorio, accion) = switch (evento) {
      'approve' => (
        T.prsAprobarTitulo,
        T.prsTextoOpcional,
        false,
        T.prsAprobar,
      ),
      'request_changes' => (
        T.prsCambiosTitulo,
        T.prsTextoObligatorio,
        true,
        T.prsCambios,
      ),
      _ => (T.prsComentarTitulo, T.prsComentario, true, T.prsPublicar),
    };
    final texto = await pedirTextoPr(
      context,
      titulo: titulo,
      detalle: '${_pr.repo} #${_pr.numero} · ${_pr.titulo}',
      etiqueta: etiqueta,
      obligatorio: obligatorio,
      accion: accion,
    );
    if (texto == null || !mounted) return;
    await _publicar('review', {'event': evento, 'body': texto}, T.prsListo);
  }

  Future<void> _mergear() async {
    final r = await showDialog<(String, bool)>(
      context: context,
      builder: (_) => DialogoMergePr(pr: _pr),
    );
    if (r == null || !mounted) return;
    await _publicar('merge', {
      'method': r.$1,
      'deleteBranch': r.$2,
    }, T.prsMergeado(_pr.numero, _pr.base));
  }

  /// Elegir revisor y después si abre una sesión nueva o va a una que ya corre.
  Future<void> _revisarCon() async {
    final rv = await showModalBottomSheet<RevisorPr>(
      context: context,
      showDragHandle: true,
      builder: (h) => SafeArea(
        child: ListView(
          shrinkWrap: true,
          children: [
            const ListTile(title: Text(T.prsRevisarCon)),
            for (final r in _revisores)
              ListTile(
                key: Key('revisor-${r.nombre}'),
                leading: const Icon(Icons.smart_toy_outlined),
                title: Text(r.nombre),
                subtitle: r.skill.isEmpty ? null : Text(r.skill),
                onTap: () => Navigator.of(h).pop(r),
              ),
          ],
        ),
      ),
    );
    if (rv == null || !mounted) return;
    final abiertas = (widget.controlador.estado?.sesiones ?? const <Sesion>[])
        .where((s) => s.tipo == 'claude' && s.viva && !s.esOrquestador)
        .toList();
    final destino = await showModalBottomSheet<Object>(
      context: context,
      showDragHandle: true,
      builder: (h) => SafeArea(
        child: ListView(
          shrinkWrap: true,
          children: [
            ListTile(title: Text(rv.nombre)),
            if (widget.alRevisar != null)
              ListTile(
                key: const Key('revisar-sesion-nueva'),
                leading: const Icon(Icons.add),
                title: const Text(T.prsSesionNueva),
                subtitle: const Text(T.prsSesionNuevaDetalle),
                onTap: () => Navigator.of(h).pop('nueva'),
              ),
            const ListTile(dense: true, title: Text(T.prsMandarAbierta)),
            if (abiertas.isEmpty)
              const ListTile(
                dense: true,
                enabled: false,
                title: Text(T.prsSinSesiones),
              )
            else
              for (final s in abiertas.take(25))
                ListTile(
                  key: Key('revisar-en-${s.id}'),
                  leading: const Icon(Icons.terminal),
                  title: Text(s.nombre),
                  subtitle: Text(s.perfil),
                  onTap: () => Navigator.of(h).pop(s),
                ),
          ],
        ),
      ),
    );
    if (!mounted || destino == null) return;
    if (destino == 'nueva') {
      await widget.alRevisar!(PedidoRevision(pr: _pr, revisor: rv));
      return;
    }
    final s = destino as Sesion;
    final ok = await confirmarAccion(
      context,
      titulo: T.prsMandarAbierta,
      detalle: T.prsMandarDetalle(rv.nombre, s.nombre),
      accion: T.prsMandar,
      destructiva: false,
    );
    if (!ok || !mounted) return;
    final mensajes = ScaffoldMessenger.of(context);
    try {
      await widget.api.enviar('POST', '${_pr.ruta}/send', {
        'reviewer': rv.nombre,
        'session': s.id,
      });
      mensajes.showSnackBar(SnackBar(content: Text(T.prsMandado(s.nombre))));
    } catch (e) {
      mensajes.showSnackBar(SnackBar(content: Text(textoDeError(e))));
    }
  }

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    final diff = _diff;
    final cortado = diff != null && diff.length > DetallePr.diffMax;
    return PopScope(
      canPop: false,
      onPopInvokedWithResult: (salio, _) {
        if (!salio) Navigator.of(context).pop(_cambio);
      },
      child: Scaffold(
        appBar: AppBar(
          title: Text('${_pr.nombreRepo} #${_pr.numero}'),
          actions: [
            IconButton(
              tooltip: T.prsAbrirGithub,
              onPressed: () => mostrarHojaEnlace(context, _pr.url),
              icon: const Icon(Icons.open_in_new),
            ),
          ],
        ),
        body: ListView(
          padding: const EdgeInsets.fromLTRB(16, 8, 16, 24),
          children: [
            Text(_pr.titulo, style: tt.titleMedium),
            const SizedBox(height: 6),
            Text(
              '${_pr.autor} · ${_pr.head} → ${_pr.base} · +${_pr.adiciones} −${_pr.borrados}',
              style: tt.bodySmall,
            ),
            const SizedBox(height: 8),
            Wrap(
              spacing: 8,
              runSpacing: 6,
              crossAxisAlignment: WrapCrossAlignment.center,
              children: [
                IconoChecks(_pr.checks),
                IconoRevision(_pr.revision),
                if (_pr.borrador) const Etiqueta(T.prsBorrador),
                if (_pr.mergeable == 'conflicts')
                  const Etiqueta(T.prsConflictos),
                for (final r in _pr.revisores)
                  Etiqueta(
                    '${r.login}${r.estado.isEmpty ? '' : ' · ${r.estado}'}',
                  ),
              ],
            ),
            if (_error.isNotEmpty) ...[
              const SizedBox(height: 10),
              Text('⚠ $_error', style: tt.bodySmall?.copyWith(color: C.bad)),
            ],
            const SizedBox(height: 14),
            if (_cuerpo == null && _error.isEmpty)
              const LinearProgressIndicator(minHeight: 2)
            else
              SelectableText(
                (_cuerpo ?? '').trim().isEmpty
                    ? T.prsSinDescripcion
                    : _cuerpo!.trim(),
                style: tt.bodyMedium,
              ),
            const SizedBox(height: 14),
            if (diff != null)
              ExpansionTile(
                key: const Key('pr-diff'),
                tilePadding: EdgeInsets.zero,
                title: Text(T.prsDiff, style: tt.titleSmall),
                children: [
                  if (cortado) Text(T.prsDiffCortado, style: tt.bodySmall),
                  if (diff.trim().isEmpty)
                    Text(T.prsSinDiff, style: tt.bodySmall)
                  else
                    SingleChildScrollView(
                      scrollDirection: Axis.horizontal,
                      child: SelectableText(
                        cortado ? diff.substring(0, DetallePr.diffMax) : diff,
                        style: const TextStyle(
                          fontFamily: 'monospace',
                          fontSize: 11,
                          height: 1.35,
                        ),
                      ),
                    ),
                ],
              ),
          ],
        ),
        bottomNavigationBar: SafeArea(
          child: Padding(
            padding: const EdgeInsets.fromLTRB(12, 6, 12, 8),
            child: Row(
              children: [
                Expanded(
                  child: FilledButton.tonal(
                    key: const Key('pr-revisar'),
                    onPressed: _enviando ? null : _revisarCon,
                    child: const Text(T.prsRevisar),
                  ),
                ),
                const SizedBox(width: 8),
                Expanded(
                  child: FilledButton(
                    key: const Key('pr-aprobar'),
                    onPressed: _enviando ? null : () => _revision('approve'),
                    child: const Text(T.prsAprobar),
                  ),
                ),
                const SizedBox(width: 4),
                PopupMenuButton<String>(
                  key: const Key('pr-mas'),
                  tooltip: T.prsMas,
                  enabled: !_enviando,
                  onSelected: (v) => v == 'merge' ? _mergear() : _revision(v),
                  itemBuilder: (_) => const [
                    PopupMenuItem(
                      value: 'request_changes',
                      child: Text(T.prsCambiosTitulo),
                    ),
                    PopupMenuItem(value: 'comment', child: Text(T.prsComentar)),
                    PopupMenuItem(value: 'merge', child: Text(T.prsMergear)),
                  ],
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

/// Pide el texto de una revisión. Devuelve null si se cancela; con `obligatorio` no deja publicar vacío.
Future<String?> pedirTextoPr(
  BuildContext context, {
  required String titulo,
  required String detalle,
  required String etiqueta,
  required bool obligatorio,
  required String accion,
}) => showDialog<String>(
  context: context,
  builder: (_) => _DialogoTexto(
    titulo: titulo,
    detalle: detalle,
    etiqueta: etiqueta,
    obligatorio: obligatorio,
    accion: accion,
  ),
);

class _DialogoTexto extends StatefulWidget {
  const _DialogoTexto({
    required this.titulo,
    required this.detalle,
    required this.etiqueta,
    required this.obligatorio,
    required this.accion,
  });

  final String titulo;
  final String detalle;
  final String etiqueta;
  final bool obligatorio;
  final String accion;

  @override
  State<_DialogoTexto> createState() => _DialogoTextoState();
}

class _DialogoTextoState extends State<_DialogoTexto> {
  final _texto = TextEditingController();

  @override
  void dispose() {
    _texto.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final vacio = _texto.text.trim().isEmpty;
    return AlertDialog(
      title: Text(widget.titulo),
      content: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text(widget.detalle, style: Theme.of(context).textTheme.bodySmall),
          const SizedBox(height: 10),
          TextField(
            key: const Key('pr-texto'),
            controller: _texto,
            minLines: 3,
            maxLines: 8,
            decoration: InputDecoration(
              labelText: widget.etiqueta,
              border: const OutlineInputBorder(),
            ),
            onChanged: (_) => setState(() {}),
          ),
        ],
      ),
      actions: [
        TextButton(
          onPressed: () => Navigator.of(context).pop(),
          child: const Text(T.cancelar),
        ),
        FilledButton(
          key: const Key('pr-publicar'),
          onPressed: widget.obligatorio && vacio
              ? null
              : () => Navigator.of(context).pop(_texto.text.trim()),
          child: Text(widget.accion),
        ),
      ],
    );
  }
}

/// Confirmación del merge: método, borrar la rama y lo que conviene saber antes. Con un bloqueo no deja seguir.
class DialogoMergePr extends StatefulWidget {
  const DialogoMergePr({super.key, required this.pr});

  final Pr pr;

  @override
  State<DialogoMergePr> createState() => _DialogoMergePrState();
}

class _DialogoMergePrState extends State<DialogoMergePr> {
  String _metodo = 'squash';
  bool _borrar = true;

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    final c = chequeoMerge(widget.pr);
    return AlertDialog(
      title: const Text(T.prsMergeTitulo),
      content: SingleChildScrollView(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(
              '${widget.pr.repo} #${widget.pr.numero} · ${widget.pr.head} → ${widget.pr.base}',
              style: tt.bodySmall,
            ),
            if (c.bloqueo != null) ...[
              const SizedBox(height: 10),
              Text(
                c.bloqueo!,
                key: const Key('merge-bloqueo'),
                style: tt.bodyMedium?.copyWith(color: C.bad),
              ),
            ] else ...[
              for (final a in c.avisos)
                Padding(
                  padding: const EdgeInsets.only(top: 6),
                  child: Text(
                    '⚠ $a',
                    style: tt.bodySmall?.copyWith(color: C.warn),
                  ),
                ),
              const SizedBox(height: 10),
              Text(T.prsMetodo, style: tt.labelMedium),
              const SizedBox(height: 4),
              SegmentedButton<String>(
                showSelectedIcon: false,
                segments: const [
                  ButtonSegment(value: 'merge', label: Text('Merge')),
                  ButtonSegment(value: 'squash', label: Text('Squash')),
                  ButtonSegment(value: 'rebase', label: Text('Rebase')),
                ],
                selected: {_metodo},
                onSelectionChanged: (s) => setState(() => _metodo = s.first),
              ),
              SwitchListTile(
                contentPadding: EdgeInsets.zero,
                title: const Text(T.prsBorrarRama),
                value: _borrar,
                onChanged: (v) => setState(() => _borrar = v),
              ),
            ],
          ],
        ),
      ),
      actions: [
        TextButton(
          onPressed: () => Navigator.of(context).pop(),
          child: const Text(T.cancelar),
        ),
        FilledButton(
          key: const Key('merge-confirmar'),
          onPressed: c.bloqueo != null
              ? null
              : () => Navigator.of(context).pop((_metodo, _borrar)),
          style: c.avisos.isEmpty
              ? null
              : FilledButton.styleFrom(
                  backgroundColor: C.bad,
                  foregroundColor: Colors.white,
                ),
          child: const Text(T.prsMergear),
        ),
      ],
    );
  }
}
