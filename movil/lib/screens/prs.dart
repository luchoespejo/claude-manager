import 'dart:async';
import 'dart:convert';

import 'package:flutter/material.dart';
import 'package:shared_preferences/shared_preferences.dart';

import '../api.dart';
import '../controlador.dart';
import '../idioma.dart';
import '../prs.dart';
import '../textos.dart';
import '../theme.dart';
import '../tiempo.dart';
import '../widgets.dart';
import 'pr_detalle.dart';
import 'prs_repos.dart';

/// Bandeja de pull requests: los PRs abiertos de los repos que se ven en la PC, por pestaña (te pidieron revisión,
/// asignados, tuyos, todos), agrupados por repo. Cada repo arranca cerrado, con su cantidad: en el celular se busca primero
/// el repo y recién después el PR. Los repos que no interesan en el teléfono se ocultan en Ajustes ([ReposPr]). La última lista queda guardada en el teléfono y se usa tal cual durante [frescura]: abrir la
/// pestaña no consulta GitHub. Pasado ese tiempo se ve lo guardado y se actualiza por detrás; tirar hacia abajo consulta
/// siempre. Es el mismo criterio que la PC.
class PanelPrs extends StatefulWidget {
  const PanelPrs({
    super.key,
    required this.api,
    required this.controlador,
    this.alRevisar,
  });

  final Api api;
  final Controlador controlador;

  /// Abre el formulario de sesión con el PR y el revisor elegidos. Sin esto el detalle solo ofrece mandar a una sesión abierta.
  final Future<void> Function(PedidoRevision pedido)? alRevisar;

  static const frescura = Duration(minutes: 15);

  @override
  State<PanelPrs> createState() => _PanelPrsState();
}

class _PanelPrsState extends State<PanelPrs> {
  static const _claveFiltro = 'ui_prs_filtro';
  static const _claveBandeja = 'prs_bandeja';

  BandejaPr? _datos;
  String _error = '';
  bool _cargando = false;
  FiltroPr _filtro = FiltroPr.revisar;
  int _seq = 0;

  /// Repos abiertos en esta visita. No se guarda: al volver a la pestaña todo arranca cerrado.
  final _abiertos = <String>{};

  @override
  void initState() {
    super.initState();
    unawaited(ReposPr.leer());
    _leerGuardado();
  }

  Future<void> _leerGuardado() async {
    try {
      final p = await SharedPreferences.getInstance();
      final f = p.getString(_claveFiltro);
      final t = p.getString(_claveBandeja);
      if (!mounted) return;
      setState(() {
        _filtro =
            FiltroPr.values.where((v) => v.name == f).firstOrNull ?? _filtro;
        if (t != null) {
          _datos = BandejaPr.desde(jsonDecode(t) as Map<String, dynamic>);
        }
      });
    } catch (_) {
      // sin nada guardado se pide a la PC
    }
    final d = _datos;
    final viejo =
        d == null ||
        DateTime.now().millisecondsSinceEpoch - d.at >
            PanelPrs.frescura.inMilliseconds;
    if (viejo) unawaited(_cargar());
  }

  Future<void> _cargar({bool refrescar = false}) async {
    final seq = ++_seq;
    setState(() => _cargando = true);
    try {
      final j = await widget.api.obtener(
        '/api/m/prs${refrescar ? '?refresh=1' : ''}',
      ) as Map<String, dynamic>;
      if (!mounted || seq != _seq) return;
      final b = BandejaPr.desde(j);
      // Si GitHub falló del todo, lo anterior se sigue viendo con el aviso: mejor que una lista vacía.
      setState(() {
        if (b.error.isEmpty || b.prs.isNotEmpty || _datos == null) _datos = b;
        _error = b.error;
      });
      if (b.error.isEmpty) {
        unawaited(
          SharedPreferences.getInstance()
              .then((p) => p.setString(_claveBandeja, jsonEncode(j)))
              .catchError((_) => false),
        );
      }
    } catch (e) {
      if (mounted && seq == _seq) setState(() => _error = textoDeError(e));
    } finally {
      if (mounted && seq == _seq) setState(() => _cargando = false);
    }
  }

  void _elegir(FiltroPr f) {
    setState(() => _filtro = f);
    SharedPreferences.getInstance()
        .then((p) => p.setString(_claveFiltro, f.name))
        .catchError((_) => false);
  }

  Future<void> _abrir(Pr p) async {
    final cambio = await Navigator.of(context).push<bool>(
      MaterialPageRoute<bool>(
        builder: (_) => DetallePr(
          api: widget.api,
          controlador: widget.controlador,
          pr: p,
          revisores: _datos?.revisores ?? const [],
          alRevisar: widget.alRevisar,
        ),
      ),
    );
    // Después de aprobar, comentar o mergear, la lista cambió en GitHub.
    if (cambio == true && mounted) unawaited(_cargar(refrescar: true));
  }

  static Map<FiltroPr, String> get _rotulos => {
    FiltroPr.revisar: T.prsRevisar,
    FiltroPr.asignados: T.prsAsignados,
    FiltroPr.mios: T.prsMios,
    FiltroPr.todos: T.prsTodos,
  };

  @override
  Widget build(BuildContext context) => ValueListenableBuilder<Set<String>>(
    valueListenable: ReposPr.ocultos,
    builder: (context, ocultos, _) => _armar(context, ocultos),
  );

  Widget _armar(BuildContext context, Set<String> ocultos) {
    final tt = Theme.of(context).textTheme;
    final d = _datos;
    List<Pr> visibles(FiltroPr f) => [
      for (final p in d?.de(f) ?? const <Pr>[])
        if (!ocultos.contains(p.repo)) p,
    ];
    final todos = d?.de(_filtro) ?? const <Pr>[];
    final grupos = agruparPorRepo(todos, ocultos);
    final filas = <Widget>[
      for (final g in grupos) ...[
        _CabezaRepo(
          grupo: g,
          abierto: _abiertos.contains(g.repo),
          alTocar: () => setState(
            () => _abiertos.contains(g.repo)
                ? _abiertos.remove(g.repo)
                : _abiertos.add(g.repo),
          ),
        ),
        if (_abiertos.contains(g.repo))
          for (final p in g.prs) FilaPr(pr: p, alTocar: () => _abrir(p)),
      ],
    ];
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        // Un control segmentado a lo ancho, como «Mi foco / Sprint» en Tarjetas: entran las cuatro vistas sin
        // desplazar de costado, y el texto se achica antes que cortarse con fuentes grandes.
        Padding(
          padding: const EdgeInsets.fromLTRB(12, 0, 12, 6),
          child: SizedBox(
            width: double.infinity,
            child: SegmentedButton<FiltroPr>(
              showSelectedIcon: false,
              style: const ButtonStyle(
                visualDensity: VisualDensity.compact,
                padding: WidgetStatePropertyAll(
                  EdgeInsets.symmetric(horizontal: 4),
                ),
              ),
              segments: [
                for (final f in FiltroPr.values)
                  ButtonSegment(
                    value: f,
                    label: FittedBox(
                      fit: BoxFit.scaleDown,
                      child: Text(
                        d == null
                            ? _rotulos[f]!
                            : '${_rotulos[f]!} ${visibles(f).length}',
                        key: Key('prs-filtro-${f.name}'),
                        maxLines: 1,
                      ),
                    ),
                  ),
              ],
              selected: {_filtro},
              onSelectionChanged: (s) => _elegir(s.first),
            ),
          ),
        ),
        if (_cargando) const LinearProgressIndicator(minHeight: 2),
        if (_error.isNotEmpty)
          Padding(
            padding: const EdgeInsets.fromLTRB(16, 6, 16, 0),
            child: Text(
              '⚠ $_error',
              style: tt.bodySmall?.copyWith(color: C.bad),
            ),
          ),
        if (d != null && d.truncada && _filtro == FiltroPr.todos)
          Padding(
            padding: const EdgeInsets.fromLTRB(16, 6, 16, 0),
            child: Text(T.prsTruncada, style: tt.bodySmall),
          ),
        Expanded(
          child: RefreshIndicator(
            onRefresh: () => _cargar(refrescar: true),
            child: d == null
                ? ListView(children: const [])
                : grupos.isEmpty
                ? ListView(
                    padding: const EdgeInsets.all(32),
                    children: [
                      Text(
                        T.prsVacio,
                        textAlign: TextAlign.center,
                        style: tt.titleMedium,
                      ),
                      const SizedBox(height: 6),
                      Text(
                        todos.isNotEmpty
                            ? T.prsOcultosTodo
                            : _filtro == FiltroPr.revisar
                            ? T.prsVacioRevisar
                            : T.prsVacioOtro,
                        textAlign: TextAlign.center,
                        style: tt.bodySmall,
                      ),
                    ],
                  )
                : ListView.separated(
                    padding: const EdgeInsets.only(bottom: 16),
                    itemCount: filas.length,
                    separatorBuilder: (_, _) =>
                        Divider(height: 1, color: C.line),
                    itemBuilder: (_, i) => filas[i],
                  ),
          ),
        ),
      ],
    );
  }
}

/// La pestaña PRs de la barra de abajo: el título y la bandeja.
class PestanaPrs extends StatelessWidget {
  const PestanaPrs({
    super.key,
    required this.api,
    required this.controlador,
    this.alRevisar,
  });

  final Api api;
  final Controlador controlador;
  final Future<void> Function(PedidoRevision pedido)? alRevisar;

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      Padding(
        padding: const EdgeInsets.fromLTRB(16, 4, 4, 0),
        child: Row(
          children: [
            Expanded(
              child: Text(
                T.prsTitulo,
                style: Theme.of(context).textTheme.titleLarge,
              ),
            ),
            IconButton(
              key: const Key('prs-elegir-repos'),
              tooltip: T.prsReposElegir,
              icon: const Icon(Icons.tune),
              onPressed: () => Navigator.of(context).push(
                MaterialPageRoute<void>(builder: (_) => const ElegirReposPr()),
              ),
            ),
          ],
        ),
      ),
      Expanded(
        child: PanelPrs(
          api: api,
          controlador: controlador,
          alRevisar: alRevisar,
        ),
      ),
    ],
  );
}

/// La fila de un repo: flecha, nombre, dueño y cuántos PRs tiene en la pestaña. Tocarla abre o cierra sus PRs.
class _CabezaRepo extends StatelessWidget {
  const _CabezaRepo({
    required this.grupo,
    required this.abierto,
    required this.alTocar,
  });

  final GrupoPr grupo;
  final bool abierto;
  final VoidCallback alTocar;

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    return InkWell(
      key: Key('prs-repo-${grupo.repo}'),
      onTap: alTocar,
      child: Container(
        color: abierto ? C.line.withValues(alpha: 0.35) : null,
        padding: const EdgeInsets.fromLTRB(8, 12, 16, 12),
        child: Row(
          children: [
            Icon(
              abierto ? Icons.expand_more : Icons.chevron_right,
              color: C.mute,
            ),
            const SizedBox(width: 6),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    grupo.nombre,
                    style: tt.titleSmall,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                  ),
                  Text(grupo.dueno, style: tt.bodySmall, maxLines: 1),
                ],
              ),
            ),
            Text('${grupo.prs.length}', style: tt.titleMedium),
          ],
        ),
      ),
    );
  }
}

/// Un PR en la lista: título, repo y número, autor, cuándo cambió y el estado de checks y revisión.
class FilaPr extends StatelessWidget {
  const FilaPr({super.key, required this.pr, required this.alTocar});

  final Pr pr;
  final VoidCallback alTocar;

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    final cuando = pr.actualizado == null
        ? ''
        : ' · ${hace(pr.actualizado!.millisecondsSinceEpoch ~/ 1000)}';
    return InkWell(
      key: Key('pr-${pr.repo}#${pr.numero}'),
      onTap: alTocar,
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 10),
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    pr.titulo,
                    style: tt.titleSmall,
                    maxLines: 2,
                    overflow: TextOverflow.ellipsis,
                  ),
                  const SizedBox(height: 3),
                  Text(
                    '${pr.nombreRepo} #${pr.numero} · ${pr.autor}$cuando',
                    style: tt.bodySmall,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                  ),
                  const SizedBox(height: 4),
                  Wrap(
                    spacing: 6,
                    runSpacing: 4,
                    children: [
                      if (pr.borrador) Etiqueta(T.prsBorrador),
                      if (pr.mergeable == 'conflicts')
                        Etiqueta(T.prsConflictos),
                      Text(
                        '+${pr.adiciones} −${pr.borrados}',
                        style: tt.bodySmall,
                      ),
                    ],
                  ),
                ],
              ),
            ),
            const SizedBox(width: 8),
            IconoChecks(pr.checks),
            const SizedBox(width: 6),
            IconoRevision(pr.revision),
          ],
        ),
      ),
    );
  }
}

class IconoChecks extends StatelessWidget {
  const IconoChecks(this.checks, {super.key});

  final String checks;

  @override
  Widget build(BuildContext context) => switch (checks) {
    'success' => Icon(
      Icons.check_circle_outline,
      size: 18,
      color: C.ok,
      semanticLabel: tr('checks ok', 'checks passing'),
    ),
    'failure' => Icon(
      Icons.cancel_outlined,
      size: 18,
      color: C.bad,
      semanticLabel: tr('checks fallan', 'checks failing'),
    ),
    'pending' => Icon(
      Icons.schedule,
      size: 18,
      color: C.warn,
      semanticLabel: tr('checks corriendo', 'checks running'),
    ),
    _ => const SizedBox(width: 18),
  };
}

class IconoRevision extends StatelessWidget {
  const IconoRevision(this.revision, {super.key});

  final String revision;

  @override
  Widget build(BuildContext context) => switch (revision) {
    'approved' => Icon(
      Icons.thumb_up_alt_outlined,
      size: 18,
      color: C.ok,
      semanticLabel: tr('aprobado', 'approved'),
    ),
    'changes' => Icon(
      Icons.edit_note,
      size: 18,
      color: C.bad,
      semanticLabel: tr('piden cambios', 'changes requested'),
    ),
    'required' => Icon(
      Icons.rate_review_outlined,
      size: 18,
      color: C.mute,
      semanticLabel: tr('falta revisión', 'review required'),
    ),
    _ => const SizedBox(width: 18),
  };
}
