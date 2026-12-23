import 'package:flutter/material.dart';

import '../api.dart';
import '../textos.dart';
import '../theme.dart';

// Campos de formulario que comparten sesión nueva y orquestador nuevo: selectores en hoja inferior, rótulos, segmentos
// y el recorrido de carpetas de la PC.

/// Una opción de un selector: lo que se manda (`valor`), cómo se llama y, si hay, una línea que la explica.
class Opcion {
  const Opcion(this.valor, this.titulo, {this.detalle, this.seccion});

  final String valor;
  final String titulo;
  final String? detalle;

  /// Encabezado que se muestra antes de la primera opción de esta sección.
  final String? seccion;
}

/// Lista de opciones en una hoja inferior. Escala con la cantidad de cuentas o modelos, que no se sabe cuántos serán.
Future<String?> elegirDe(
  BuildContext context,
  String titulo,
  List<Opcion> opciones,
  String actual,
) => showModalBottomSheet<String>(
  context: context,
  backgroundColor: C.surface,
  isScrollControlled: true,
  builder: (hoja) {
    final tt = Theme.of(hoja).textTheme;
    String? seccionAnterior;
    final filas = <Widget>[];
    for (final o in opciones) {
      if (o.seccion != null && o.seccion != seccionAnterior) {
        filas.add(
          Padding(
            padding: const EdgeInsets.fromLTRB(16, 14, 16, 4),
            child: Text(
              o.seccion!.toUpperCase(),
              style: TextStyle(
                color: C.mute,
                fontSize: 11,
                letterSpacing: 0.6,
              ),
            ),
          ),
        );
      }
      seccionAnterior = o.seccion;
      filas.add(
        ListTile(
          minVerticalPadding: 10,
          title: Text(o.titulo),
          subtitle: (o.detalle ?? '').isEmpty
              ? null
              : Text(o.detalle!, style: tt.bodySmall),
          trailing: o.valor == actual
              ? Icon(Icons.check, color: C.accent, size: 20)
              : null,
          onTap: () => Navigator.of(hoja).pop(o.valor),
        ),
      );
    }
    return SafeArea(
      child: ConstrainedBox(
        constraints: BoxConstraints(
          maxHeight: MediaQuery.sizeOf(hoja).height * 0.75,
        ),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Padding(
              padding: const EdgeInsets.fromLTRB(16, 16, 16, 6),
              child: Text(titulo, style: tt.titleMedium),
            ),
            Flexible(child: ListView(shrinkWrap: true, children: filas)),
          ],
        ),
      ),
    );
  },
);

/// Un campo que no se escribe sino que se elige: muestra lo elegido y, debajo, una línea de apoyo (por ejemplo el correo).
class CampoElegible extends StatelessWidget {
  const CampoElegible({
    super.key,
    required this.titulo,
    required this.alTocar,
    this.detalle,
    this.clave,
    this.vacio = false,
  });

  final String titulo;
  final String? detalle;
  final VoidCallback? alTocar;
  final Key? clave;

  /// Todavía no se eligió nada: el texto es una invitación a elegir y se ve apagado.
  final bool vacio;

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    return Material(
      key: clave,
      color: C.raised,
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(10),
        side: BorderSide(color: C.line),
      ),
      clipBehavior: Clip.antiAlias,
      child: InkWell(
        onTap: alTocar,
        child: Padding(
          padding: const EdgeInsets.fromLTRB(12, 10, 8, 10),
          child: Row(
            children: [
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      titulo,
                      style: vacio ? tt.bodyMedium?.copyWith(color: C.mute) : tt.bodyMedium,
                    ),
                    if ((detalle ?? '').isNotEmpty)
                      Text(detalle!, style: tt.bodySmall),
                  ],
                ),
              ),
              Icon(Icons.expand_more, color: C.mute),
            ],
          ),
        ),
      ),
    );
  }
}

class Rotulo extends StatelessWidget {
  const Rotulo(this.texto, {super.key});

  final String texto;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.only(top: 16, bottom: 6),
    child: Text(texto, style: Theme.of(context).textTheme.bodySmall),
  );
}

class Segmentos<V> extends StatelessWidget {
  const Segmentos({
    super.key,
    required this.valor,
    required this.opciones,
    required this.alElegir,
  });

  final V valor;
  final Map<V, String> opciones;
  final void Function(V) alElegir;

  @override
  Widget build(BuildContext context) => SegmentedButton<V>(
    showSelectedIcon: false,
    segments: [
      for (final e in opciones.entries)
        ButtonSegment(value: e.key, label: Text(e.value)),
    ],
    selected: {valor},
    emptySelectionAllowed: true,
    onSelectionChanged: (s) {
      if (s.isNotEmpty) alElegir(s.first);
    },
  );
}

/// Recorre las carpetas de la PC (`/api/dirs`) para elegir una. Solo lista nombres de carpetas.
class ElegirCarpeta extends StatefulWidget {
  const ElegirCarpeta({super.key, required this.api, required this.inicial});

  final Api api;
  final String inicial;

  @override
  State<ElegirCarpeta> createState() => ElegirCarpetaState();
}

class ElegirCarpetaState extends State<ElegirCarpeta> {
  late String _ruta = widget.inicial;
  String _padre = '';
  List<String> _dirs = const [];
  bool _cargando = true;
  String? _error;

  /// Falla al crear una carpeta. Va dentro de la hoja: un SnackBar queda tapado por ella y no se vería.
  String? _aviso;

  @override
  void initState() {
    super.initState();
    _ir(_ruta);
  }

  Future<void> _ir(String ruta) async {
    setState(() {
      _cargando = true;
      _error = null;
    });
    try {
      final j = await widget.api.obtener(
        '/api/dirs?path=${Uri.encodeQueryComponent(ruta)}',
      ) as Map<String, dynamic>;
      if (!mounted) return;
      setState(() {
        _ruta = j['path'] as String? ?? ruta;
        _padre = j['parent'] as String? ?? '';
        _dirs = [for (final d in (j['dirs'] as List? ?? const [])) d as String];
        _cargando = false;
      });
    } on ApiError catch (e) {
      if (mounted) {
        setState(() {
          _error = e.message;
          _cargando = false;
        });
      }
    }
  }

  /// Crea una subcarpeta en la que se está mirando y entra en ella, para poder usarla enseguida.
  Future<void> _nueva() async {
    final c = TextEditingController();
    final nombre = await showDialog<String>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: const Text(T.nuevaCarpeta),
        content: TextField(
          controller: c,
          autofocus: true,
          autocorrect: false,
          decoration: const InputDecoration(hintText: T.nombreCarpeta),
          onSubmitted: (v) => Navigator.of(ctx).pop(v.trim()),
        ),
        actions: [
          TextButton(onPressed: () => Navigator.of(ctx).pop(), child: const Text(T.cancelar)),
          FilledButton(
            onPressed: () => Navigator.of(ctx).pop(c.text.trim()),
            child: const Text(T.crearCarpeta),
          ),
        ],
      ),
    );
    c.dispose();
    if (nombre == null || nombre.isEmpty) return;
    setState(() => _aviso = null);
    try {
      final r = await widget.api.enviar('POST', '/api/mkdir', {'parent': _ruta, 'name': nombre})
          as Map<String, dynamic>;
      await _ir(r['path'] as String? ?? _ruta);
    } on ApiError catch (e) {
      if (mounted) setState(() => _aviso = e.message);
    }
  }

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    return SafeArea(
      child: SizedBox(
        height: MediaQuery.of(context).size.height * 0.7,
        child: Column(
          children: [
            Padding(
              padding: const EdgeInsets.fromLTRB(16, 14, 16, 6),
              child: Row(
                children: [
                  Expanded(
                    child: Text(
                      _ruta,
                      overflow: TextOverflow.ellipsis,
                      style: mono,
                    ),
                  ),
                  IconButton(
                    key: const Key('carpeta-nueva'),
                    tooltip: T.nuevaCarpeta,
                    icon: const Icon(Icons.create_new_folder_outlined),
                    onPressed: _cargando ? null : _nueva,
                  ),
                  TextButton(
                    onPressed: () => Navigator.of(context).pop(_ruta),
                    child: const Text(T.usarEstaCarpeta),
                  ),
                ],
              ),
            ),
            if (_aviso != null)
              Padding(
                padding: const EdgeInsets.fromLTRB(16, 0, 16, 6),
                child: Align(
                  alignment: Alignment.centerLeft,
                  child: Text(_aviso!, style: TextStyle(color: C.bad, fontSize: 12)),
                ),
              ),
            Expanded(
              child: _cargando
                  ? const Center(
                      child: CircularProgressIndicator(strokeWidth: 2),
                    )
                  : _error != null
                  ? Center(child: Text(_error!, style: tt.bodySmall))
                  : ListView(
                      children: [
                        if (_padre.isNotEmpty && _padre != _ruta)
                          ListTile(
                            dense: true,
                            leading: const Icon(Icons.arrow_upward, size: 18),
                            title: const Text('..'),
                            onTap: () => _ir(_padre),
                          ),
                        for (final d in _dirs)
                          ListTile(
                            dense: true,
                            leading: Icon(
                              Icons.folder_outlined,
                              size: 18,
                              color: C.mute,
                            ),
                            title: Text(d),
                            onTap: () => _ir('${_ruta == '/' ? '' : _ruta}/$d'),
                          ),
                        if (_dirs.isEmpty)
                          Padding(
                            padding: const EdgeInsets.all(24),
                            child: Center(
                              child: Text(
                                T.sinSubcarpetas,
                                style: tt.bodySmall,
                              ),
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
