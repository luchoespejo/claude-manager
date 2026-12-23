import 'package:flutter/material.dart';

import '../api.dart';
import '../modelos.dart';
import '../textos.dart';
import '../theme.dart';
import '../tiempo.dart';
import '../widgets.dart';

/// Pestaña Git: rama, cambios sin commitear y últimos commits. Solo lectura: stage y commit se piden en el chat.
class PestanaGit extends StatelessWidget {
  const PestanaGit({
    super.key,
    required this.api,
    required this.sesionId,
    this.avisos,
  });

  final Api api;
  final String sesionId;

  /// Avisa cuando el servidor dice que algo cambió: la pestaña vuelve a pedir el estado de git.
  final Listenable? avisos;

  Future<EstadoGit> _pedir() async {
    final base = '/api/sessions/$sesionId/git';
    final estado = await api.obtener(base) as Map<String, dynamic>;
    if (estado['repo'] != true) return EstadoGit.desde(estado, null);
    final grafo =
        await api.obtener('$base/graph?limit=15') as Map<String, dynamic>;
    return EstadoGit.desde(estado, grafo);
  }

  void _diff(BuildContext context, String titulo, String consulta) =>
      Navigator.of(context).push(
        MaterialPageRoute<void>(
          builder: (_) => VistaDiff(
            api: api,
            sesionId: sesionId,
            titulo: titulo,
            consulta: consulta,
          ),
        ),
      );

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    return Carga<EstadoGit>.conRecarga(
      pedir: _pedir,
      avisos: avisos,
      dibujarConRecarga: (context, g, recargar) {
        if (!g.hayRepo) {
          return Center(child: Text(T.sinRepo, style: tt.bodySmall));
        }
        return Column(
          children: [
            Expanded(
              child: RefreshIndicator(
                onRefresh: recargar,
                child: ListView(
                  physics: const AlwaysScrollableScrollPhysics(),
                  padding: const EdgeInsets.fromLTRB(14, 10, 14, 12),
                  children: [
                    Row(
                      children: [
                        Icon(Icons.call_split, size: 16, color: C.accent),
                        const SizedBox(width: 6),
                        Expanded(
                          child: Text(
                            g.rama,
                            overflow: TextOverflow.ellipsis,
                            style: tt.titleMedium,
                          ),
                        ),
                        const Etiqueta(T.soloLectura),
                      ],
                    ),
                    const SizedBox(height: 4),
                    if (g.carpeta.isNotEmpty)
                      Text(g.carpeta, style: tt.bodySmall),
                    Text(
                      T.porSubirBajar(g.porSubir, g.porBajar),
                      style: tt.bodySmall,
                    ),
                    _Titulo(T.cambiosSinCommit, g.cambios.length),
                    if (g.cambios.isEmpty)
                      Padding(
                        padding: const EdgeInsets.symmetric(vertical: 8),
                        child: Text(T.sinCambios, style: tt.bodySmall),
                      ),
                    for (final c in g.cambios)
                      _Linea(
                        marca: c.letra,
                        icono: infoCambio(c.letra).$1,
                        significado: infoCambio(c.letra).$2,
                        color: c.letra == '??'
                            ? C.ok
                            : (c.letra == 'D'
                                  ? C.bad
                                  : (c.letra == 'U' ? C.warn : C.accent)),
                        texto: c.ruta,
                        alTocar: () => _diff(
                          context,
                          c.ruta,
                          'path=${Uri.encodeQueryComponent(c.ruta)}&mode=${c.modoDiff}',
                        ),
                      ),
                    _Titulo(T.ultimosCommits, g.commits.length),
                    for (final c in g.commits)
                      _Linea(
                        marca: c.corto,
                        color: C.mute,
                        texto: c.asunto,
                        detalle: hace(c.en),
                        alTocar: () => _diff(
                          context,
                          '${c.corto} ${c.asunto}',
                          'mode=commit&hash=${c.hash}',
                        ),
                      ),
                  ],
                ),
              ),
            ),
            const PieAviso(T.avisoGit),
          ],
        );
      },
    );
  }
}

/// Ícono y nombre de lo que significa la letra de estado de un cambio. La letra y el color solos no dicen nada a quien no
/// conoce git ni a un lector de pantalla.
(IconData, String) infoCambio(String letra) => switch (letra) {
  '??' => (Icons.fiber_new_outlined, T.cambioNuevo),
  'A' => (Icons.add_circle_outline, T.cambioAgregado),
  'D' => (Icons.remove_circle_outline, T.cambioBorrado),
  'R' => (Icons.drive_file_rename_outline, T.cambioRenombrado),
  'U' => (Icons.warning_amber_rounded, T.cambioConflicto),
  _ => (Icons.edit_outlined, T.cambioModificado),
};

class _Titulo extends StatelessWidget {
  const _Titulo(this.texto, this.cantidad);

  final String texto;
  final int cantidad;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.only(top: 16, bottom: 4),
    child: Row(
      children: [
        Text(
          texto.toUpperCase(),
          style: TextStyle(color: C.mute, fontSize: 11, letterSpacing: 0.6),
        ),
        const SizedBox(width: 8),
        Text('$cantidad', style: TextStyle(color: C.mute, fontSize: 11)),
      ],
    ),
  );
}

class _Linea extends StatelessWidget {
  const _Linea({
    required this.marca,
    required this.color,
    required this.texto,
    required this.alTocar,
    this.detalle,
    this.icono,
    this.significado,
  });

  /// Ícono y significado del estado: solo los cambios los tienen (un commit no tiene letra).
  final IconData? icono;
  final String? significado;
  final String marca;
  final Color color;
  final String texto;
  final String? detalle;
  final VoidCallback alTocar;

  @override
  Widget build(BuildContext context) => InkWell(
    onTap: alTocar,
    child: Container(
      constraints: const BoxConstraints(minHeight: 48),
      decoration: BoxDecoration(
        border: Border(bottom: BorderSide(color: C.line)),
      ),
      child: Row(
        children: [
          Semantics(
            label: significado,
            excludeSemantics: significado != null,
            child: SizedBox(
              width: icono == null ? 56 : 64,
              child: Row(
                children: [
                  if (icono != null) ...[
                    Icon(icono, size: 14, color: color),
                    const SizedBox(width: 4),
                  ],
                  Flexible(
                    child: Text(
                      marca,
                      style: TextStyle(
                        color: color,
                        fontSize: 12,
                        fontFamily: 'monospace',
                      ),
                    ),
                  ),
                ],
              ),
            ),
          ),
          Expanded(
            child: Text(texto, maxLines: 1, overflow: TextOverflow.ellipsis),
          ),
          if (detalle != null)
            Text(detalle!, style: Theme.of(context).textTheme.bodySmall),
        ],
      ),
    ),
  );
}

/// Un diff, coloreado línea a línea. `consulta` es la cola de la URL de `/git/diff` (ruta y modo, o commit).
class VistaDiff extends StatelessWidget {
  const VistaDiff({
    super.key,
    required this.api,
    this.sesionId = '',
    required this.titulo,
    this.consulta = '',
    this.ruta,
  });

  final Api api;
  final String sesionId;
  final String titulo;
  final String consulta;

  /// Otra ruta que devuelve un diff en texto (el de un worker o de un run de un orquestador); pisa a `consulta`.
  final String? ruta;

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    return Scaffold(
      body: SafeArea(
        child: Column(
          children: [
            Padding(
              padding: const EdgeInsets.fromLTRB(4, 6, 14, 6),
              child: Row(
                children: [
                  IconButton(
                    tooltip: T.volver,
                    onPressed: () => Navigator.of(context).maybePop(),
                    icon: const Icon(Icons.arrow_back),
                    constraints: const BoxConstraints(
                      minWidth: 48,
                      minHeight: 48,
                    ),
                  ),
                  Expanded(
                    child: Text(
                      titulo,
                      overflow: TextOverflow.ellipsis,
                      style: tt.titleMedium,
                    ),
                  ),
                  const Etiqueta(T.soloLectura),
                ],
              ),
            ),
            Expanded(
              child: Carga<String>(
                pedir: () async {
                  try {
                    return await api.obtenerTexto(
                      ruta ?? '/api/sessions/$sesionId/git/diff?$consulta',
                    );
                  } on ApiError catch (e) {
                    if (e.status == 403) throw ApiError(403, T.archivoSensible);
                    rethrow;
                  }
                },
                dibujar: (context, texto) => texto.trim().isEmpty
                    ? Center(child: Text(T.sinDiff, style: tt.bodySmall))
                    // Un solo scroll (vertical y perezoso): las líneas largas se parten en vez de abrir un segundo
                    // scroll horizontal anidado, que peleaba con el vertical y construía todas las líneas de golpe.
                    : Builder(
                        builder: (context) {
                          final lineas = texto.split('\n');
                          return ListView.builder(
                            padding: const EdgeInsets.symmetric(vertical: 8),
                            itemCount: lineas.length,
                            itemBuilder: (_, i) => _LineaDiff(lineas[i]),
                          );
                        },
                      ),
              ),
            ),
          ],
        ),
      ),
    );
  }
}

/// Color de una línea de diff según su inicio. Se separa para probarlo sin dibujar.
({Color? texto, Color? fondo}) colorDeLineaDiff(String l) {
  if (l.startsWith('+++') ||
      l.startsWith('---') ||
      l.startsWith('diff ') ||
      l.startsWith('index ')) {
    return (texto: C.mute, fondo: null);
  }
  if (l.startsWith('@@')) {
    return (texto: C.accent, fondo: C.accent.withValues(alpha: 0.08));
  }
  if (l.startsWith('+')) {
    return (texto: C.ok, fondo: C.ok.withValues(alpha: 0.10));
  }
  if (l.startsWith('-')) {
    return (texto: C.bad, fondo: C.bad.withValues(alpha: 0.10));
  }
  return (texto: null, fondo: null);
}

class _LineaDiff extends StatelessWidget {
  const _LineaDiff(this.linea);

  final String linea;

  @override
  Widget build(BuildContext context) {
    final c = colorDeLineaDiff(linea);
    return Container(
      color: c.fondo,
      padding: const EdgeInsets.symmetric(horizontal: 14),
      child: Text(
        linea.isEmpty ? ' ' : linea,
        style: TextStyle(
          fontFamily: 'monospace',
          fontSize: 12,
          height: 1.4,
          color: c.texto ?? C.fg,
        ),
      ),
    );
  }
}
