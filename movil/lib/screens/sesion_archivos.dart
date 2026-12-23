import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_markdown_plus/flutter_markdown_plus.dart';

import '../api.dart';
import '../modelos.dart';
import '../textos.dart';
import '../theme.dart';
import '../widgets.dart';

/// Pestaña Archivos: recorre la carpeta de la sesión en la PC. Solo lectura. La carpeta sale siempre de la sesión en el
/// servidor, la app solo manda una ruta relativa.
class Archivos extends StatefulWidget {
  const Archivos({
    super.key,
    required this.api,
    required this.sesionId,
    required this.raiz,
    this.cwd = '',
  });

  final Api api;
  final String sesionId;

  /// Ruta de la carpeta de la sesión en la PC. Vacía si no se conoce: entonces no se ofrece copiar la ruta completa.
  final String cwd;

  /// Nombre de la carpeta raíz, para el recorrido de migas («claude-manager / docs»).
  final String raiz;

  @override
  State<Archivos> createState() => _ArchivosState();
}

class _ArchivosState extends State<Archivos> {
  String _ruta = '';

  Future<List<Entrada>> _pedir() async {
    final j = await widget.api.obtener(
      '/api/sessions/${widget.sesionId}/files?path=${Uri.encodeQueryComponent(_ruta)}',
    ) as Map<String, dynamic>;
    return [
      for (final e in (j['entries'] as List? ?? const []))
        Entrada(
          nombre: (e as Map)['name'] as String,
          carpeta: e['dir'] == true,
        ),
    ];
  }

  String _hija(String nombre) => _ruta.isEmpty ? nombre : '$_ruta/$nombre';

  void _subir() {
    final i = _ruta.lastIndexOf('/');
    setState(() => _ruta = i < 0 ? '' : _ruta.substring(0, i));
  }

  void _abrir(Entrada e) {
    if (e.carpeta) {
      setState(() => _ruta = _hija(e.nombre));
    } else {
      Navigator.of(context).push(
        MaterialPageRoute<void>(
          builder: (_) => Visor(
            api: widget.api,
            sesionId: widget.sesionId,
            ruta: _hija(e.nombre),
          ),
        ),
      );
    }
  }

  /// Mantener apretado: copia la ruta para referenciar el archivo desde otra sesión. La completa es la de la PC; la
  /// relativa sirve cuando la otra sesión está en el mismo repo.
  Future<void> _copiarRuta(Entrada e) async {
    final rel = _hija(e.nombre);
    final completa = unirRuta(widget.cwd, rel);
    final elegida = await showModalBottomSheet<String>(
      context: context,
      backgroundColor: C.surface,
      builder: (ctx) => SafeArea(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            const SizedBox(height: 8),
            if (widget.cwd.isNotEmpty)
              ListTile(
                leading: Icon(Icons.content_copy_outlined, color: C.mute, size: 20),
                title: const Text(T.copiarRutaCompleta),
                subtitle: Text(completa, maxLines: 2, overflow: TextOverflow.ellipsis),
                onTap: () => Navigator.of(ctx).pop(completa),
              ),
            ListTile(
              leading: Icon(Icons.subdirectory_arrow_right, color: C.mute, size: 20),
              title: const Text(T.copiarRutaEnRepo),
              subtitle: Text(rel, maxLines: 2, overflow: TextOverflow.ellipsis),
              onTap: () => Navigator.of(ctx).pop(rel),
            ),
            const SizedBox(height: 8),
          ],
        ),
      ),
    );
    if (elegida == null || !mounted) return;
    final mensajes = ScaffoldMessenger.of(context);
    await Clipboard.setData(ClipboardData(text: elegida));
    mensajes.showSnackBar(const SnackBar(content: Text(T.rutaCopiada)));
  }

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Padding(
          padding: const EdgeInsets.fromLTRB(14, 10, 14, 6),
          child: Row(
            children: [
              Expanded(
                child: Text(
                  _ruta.isEmpty
                      ? widget.raiz
                      : '${widget.raiz} / ${_ruta.split('/').join(' / ')}',
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: tt.bodySmall,
                ),
              ),
              const Etiqueta(T.soloLectura),
            ],
          ),
        ),
        Expanded(
          // La clave incluye la ruta: al cambiar de carpeta se vuelve a pedir y se muestra «cargando».
          child: Carga<List<Entrada>>(
            key: ValueKey(_ruta),
            pedir: _pedir,
            dibujar: (context, lista) => ListView(
              padding: const EdgeInsets.fromLTRB(14, 0, 14, 12),
              children: [
                if (_ruta.isNotEmpty)
                  _Fila(
                    icono: Icons.arrow_upward,
                    texto: T.subirNivel,
                    alTocar: _subir,
                  ),
                for (final e in lista)
                  _Fila(
                    icono: e.carpeta
                        ? Icons.folder_outlined
                        : Icons.description_outlined,
                    texto: e.nombre,
                    alTocar: () => _abrir(e),
                    alMantener: () => _copiarRuta(e),
                  ),
                if (lista.isEmpty)
                  Padding(
                    padding: const EdgeInsets.only(top: 24),
                    child: Center(
                      child: Text(T.carpetaVacia, style: tt.bodySmall),
                    ),
                  ),
              ],
            ),
          ),
        ),
        const PieAviso(T.avisoSoloLectura),
      ],
    );
  }
}

class _Fila extends StatelessWidget {
  const _Fila({
    required this.icono,
    required this.texto,
    required this.alTocar,
    this.alMantener,
  });

  final IconData icono;
  final String texto;
  final VoidCallback alTocar;
  final VoidCallback? alMantener;

  @override
  Widget build(BuildContext context) => InkWell(
    onTap: alTocar,
    onLongPress: alMantener,
    child: Container(
      height: 44,
      decoration: BoxDecoration(
        border: Border(bottom: BorderSide(color: C.line)),
      ),
      child: Row(
        children: [
          Icon(icono, size: 18, color: C.mute),
          const SizedBox(width: 12),
          Expanded(child: Text(texto, overflow: TextOverflow.ellipsis)),
        ],
      ),
    ),
  );
}

/// Ruta de un archivo de la sesión en la PC: respeta la barra de la propia ruta (en Windows es `\\`).
String unirRuta(String base, String rel) {
  if (base.isEmpty) return rel;
  final sep = base.contains('\\') && !base.contains('/') ? '\\' : '/';
  final b = base.endsWith(sep) ? base.substring(0, base.length - 1) : base;
  return '$b$sep${sep == '/' ? rel : rel.replaceAll('/', sep)}';
}

/// Un archivo de texto. Los `.md` se pueden ver formateados o como código.
class Visor extends StatefulWidget {
  const Visor({
    super.key,
    required this.api,
    required this.sesionId,
    required this.ruta,
    this.rutaApi,
  });

  final Api api;
  final String sesionId;
  final String ruta;

  /// Ruta del servidor si no es `/file` (el git lo pide por `/git/file`).
  final String? rutaApi;

  @override
  State<Visor> createState() => _VisorState();
}

class _VisorState extends State<Visor> {
  bool _formateado = true;

  /// Texto ya traído del archivo: el botón de copiar lo usa sin volver a pedirlo. Null mientras carga o si falló.
  String? _texto;

  bool get _esMarkdown => widget.ruta.toLowerCase().endsWith('.md');

  /// Las imágenes van por su propia ruta del servidor (solo PNG, JPG, GIF y WebP; nunca SVG).
  bool get _esImagen =>
      widget.rutaApi == null &&
      RegExp(r'\.(png|jpe?g|gif|webp)$', caseSensitive: false).hasMatch(widget.ruta);

  Future<Uint8List> _pedirImagen() async {
    try {
      return await widget.api.obtenerBytes(
        '/api/sessions/${widget.sesionId}/image?path=${Uri.encodeQueryComponent(widget.ruta)}',
      );
    } on ApiError catch (e) {
      if (e.status == 415) throw ApiError(415, T.noSePuedeMostrar);
      if (e.status == 403) throw ApiError(403, T.archivoSensible);
      rethrow;
    }
  }

  Future<String> _pedir() async {
    try {
      final base = widget.rutaApi ?? '/api/sessions/${widget.sesionId}/file';
      final texto = await widget.api.obtenerTexto(
        '$base?path=${Uri.encodeQueryComponent(widget.ruta)}',
      );
      if (mounted) setState(() => _texto = texto);
      return texto;
    } on ApiError catch (e) {
      if (e.status == 415) throw ApiError(415, T.noSePuedeMostrar);
      if (e.status == 403) throw ApiError(403, T.archivoSensible);
      rethrow;
    }
  }

  @override
  Widget build(BuildContext context) {
    final nombre = widget.ruta.split('/').last;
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
                      minWidth: 44,
                      minHeight: 44,
                    ),
                  ),
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(
                          nombre,
                          overflow: TextOverflow.ellipsis,
                          style: tt.titleMedium,
                        ),
                        Text(
                          widget.ruta,
                          overflow: TextOverflow.ellipsis,
                          style: tt.bodySmall,
                        ),
                      ],
                    ),
                  ),
                  // Seleccionar varios párrafos en el chat es incómodo: se pide un .md y se copia entero desde acá.
                  if (!_esImagen)
                    IconButton(
                      tooltip: T.copiarArchivo,
                      onPressed: _texto == null
                          ? null
                          : () async {
                              final mensajes = ScaffoldMessenger.of(context);
                              await Clipboard.setData(ClipboardData(text: _texto!));
                              mensajes.showSnackBar(
                                const SnackBar(content: Text(T.archivoCopiado)),
                              );
                            },
                      icon: const Icon(Icons.copy_outlined),
                      constraints: const BoxConstraints(minWidth: 44, minHeight: 44),
                    ),
                  const Etiqueta(T.soloLectura),
                ],
              ),
            ),
            if (_esMarkdown)
              Padding(
                padding: const EdgeInsets.symmetric(horizontal: 14),
                child: SegmentedButton<bool>(
                  showSelectedIcon: false,
                  segments: const [
                    ButtonSegment(value: true, label: Text(T.vistaFormateada)),
                    ButtonSegment(value: false, label: Text(T.vistaCodigo)),
                  ],
                  selected: {_formateado},
                  onSelectionChanged: (v) =>
                      setState(() => _formateado = v.first),
                ),
              ),
            if (_esImagen)
              Expanded(
                child: Carga<Uint8List>(
                  pedir: _pedirImagen,
                  // Pellizcar para acercar; Image.memory no sale de la pantalla aunque la captura sea enorme.
                  dibujar: (context, bytes) => InteractiveViewer(
                    maxScale: 6,
                    child: Center(child: Image.memory(bytes, fit: BoxFit.contain)),
                  ),
                ),
              )
            else
            Expanded(
              child: Carga<String>(
                pedir: _pedir,
                dibujar: (context, texto) => _esMarkdown && _formateado
                    ? Markdown(
                        data: texto,
                        selectable: true,
                        padding: const EdgeInsets.all(14),
                        styleSheet: MarkdownStyleSheet(
                          p: tt.bodyMedium,
                          code: TextStyle(
                            fontFamily: 'monospace',
                            fontSize: 12,
                            backgroundColor: C.raised,
                          ),
                          codeblockDecoration: BoxDecoration(
                            color: C.raised,
                            borderRadius: BorderRadius.circular(8),
                          ),
                        ),
                      )
                    : SingleChildScrollView(
                        padding: const EdgeInsets.all(14),
                        scrollDirection: Axis.vertical,
                        child: SingleChildScrollView(
                          scrollDirection: Axis.horizontal,
                          child: SelectableText(
                            texto,
                            style: const TextStyle(
                              fontFamily: 'monospace',
                              fontSize: 12,
                              height: 1.4,
                            ),
                          ),
                        ),
                      ),
              ),
            ),
          ],
        ),
      ),
    );
  }
}
