import 'dart:typed_data';

import 'package:flutter/material.dart';

import '../api.dart';
import '../dictado.dart';
import '../groq.dart';
import '../imagen.dart';
import '../textos.dart';
import '../theme.dart';
import 'hoja_con_teclado.dart';
import 'estado_dictado.dart';

/// Hoja para adjuntar imágenes (hasta [maxImagenes]) y acompañarlas con un texto, que se puede escribir o dictar en la
/// misma caja. Al enviar se suben todas a la PC y se escribe en el chat un solo mensaje: las rutas y el texto. Claude
/// adjunta cada imagen sola al ver su ruta. `alEnviar` devuelve false si no hubo conexión.
Future<void> mostrarHojaImagen(
  BuildContext context,
  Api api,
  String sesionId,
  Selector selector,
  bool Function(String) alEnviar, {
  Grabadora Function()? grabadoraDe,
  Groq? groq,
  String textoInicial = '',
  void Function(String)? alEscribir,
}) => showModalBottomSheet<void>(
  context: context,
  backgroundColor: C.surface,
  isScrollControlled: true,
  builder: (hoja) => hojaConTeclado(
    hoja,
    HojaImagen(
      api: api,
      sesionId: sesionId,
      selector: selector,
      alEnviar: alEnviar,
      grabadoraDe: grabadoraDe,
      groq: groq,
      textoInicial: textoInicial,
      alEscribir: alEscribir,
    ),
  ),
);

class HojaImagen extends StatefulWidget {
  const HojaImagen({
    super.key,
    required this.api,
    required this.sesionId,
    required this.selector,
    required this.alEnviar,
    this.grabadoraDe,
    this.groq,
    this.textoInicial = '',
    this.alEscribir,
  });

  final Api api;
  final String sesionId;
  final Selector selector;
  final bool Function(String) alEnviar;

  /// Lo que ya estaba escrito en la caja del chat: la hoja arranca con eso, para que adjuntar no parta el mensaje en dos.
  final String textoInicial;

  /// Cada cambio del texto de la hoja se copia a la caja del chat. Si se cierra sin enviar, lo escrito queda ahí; si se
  /// envía, el chat vacía su caja (porque el texto salió junto con las imágenes).
  final void Function(String)? alEscribir;

  /// Sin grabadora no hay micrófono en la caja (las pruebas que no lo usan no la pasan).
  final Grabadora Function()? grabadoraDe;
  final Groq? groq;

  @override
  State<HojaImagen> createState() => _HojaImagenState();
}

class _HojaImagenState extends State<HojaImagen> {
  final _imgs = <ArchivoImagen>[];

  /// Ruta en la PC de las que ya se subieron: si un envío falla a la mitad, al reintentar no se vuelven a subir.
  final _rutas = <ArchivoImagen, String>{};
  final _texto = TextEditingController();
  bool _subiendo = false;

  /// Por qué falló el último envío. Se muestra dentro de la hoja: un aviso aparte quedaría detrás de ella.
  String? _fallo;
  Dictado? _dictado;
  bool _recogido = false;

  /// Ya salió el mensaje: desde ahí lo que cambie en esta caja (foco, teclado que se cierra) no vuelve a copiarse al chat,
  /// o el texto que se acababa de mandar reaparecía en la caja de abajo.
  bool _enviado = false;

  @override
  void initState() {
    super.initState();
    _texto.text = widget.textoInicial;
    _texto.selection = TextSelection.collapsed(offset: _texto.text.length);
    _texto.addListener(() {
      if (!_enviado) widget.alEscribir?.call(_texto.text);
    });
    final g = widget.grabadoraDe;
    if (g != null) {
      _dictado = Dictado(widget.api, g(), groq: widget.groq)
        ..addListener(_cambioDictado);
    }
  }

  @override
  void dispose() {
    _dictado?.removeListener(_cambioDictado);
    _dictado?.dispose();
    _texto.dispose();
    super.dispose();
  }

  /// Cuando el dictado termina de transcribir, el texto se suma a la caja (después de lo que ya había), una sola vez.
  void _cambioDictado() {
    final d = _dictado!;
    if (d.etapa == EtapaDictado.grabando) _recogido = false;
    if (d.etapa == EtapaDictado.revisando && !_recogido) {
      _recogido = true;
      final nuevo = d.texto.trim();
      if (nuevo.isNotEmpty) {
        final previo = _texto.text.trimRight();
        _texto.text = previo.isEmpty ? nuevo : '$previo $nuevo';
        _texto.selection = TextSelection.collapsed(offset: _texto.text.length);
      }
    }
    if (mounted) setState(() {});
  }

  int get _lugar => maxImagenes - _imgs.length;

  Future<void> _sumar(Future<List<ArchivoImagen>> Function() de) async {
    try {
      final nuevas = await de();
      if (nuevas.isNotEmpty && mounted) {
        setState(() => _imgs.addAll(nuevas.take(_lugar)));
      }
    } catch (_) {
      // Permiso de cámara denegado o selector cancelado a la fuerza: se queda como estaba.
    }
  }

  Future<List<ArchivoImagen>> _una(Future<ArchivoImagen?> Function() de) async {
    final i = await de();
    return i == null ? [] : [i];
  }

  Future<void> _enviar() async {
    final nav = Navigator.of(context);
    setState(() {
      _subiendo = true;
      _fallo = null;
    });
    try {
      for (final img in _imgs) {
        _rutas[img] ??= img.esArchivo
            ? await subirArchivo(widget.api, widget.sesionId, img)
            : await subirImagen(widget.api, widget.sesionId, img);
      }
      final t = _texto.text.trim();
      final mensaje = [
        for (final i in _imgs) _rutas[i]!,
        if (t.isNotEmpty) t,
      ].join(' ');
      _enviado = true;
      if (widget.alEnviar(mensaje)) {
        nav.pop();
        return;
      }
      _enviado = false;
      _fallo = T.noSeEnvio;
    } on ApiError catch (e) {
      // Un 404 al adjuntar un archivo es un servidor viejo que todavía no tiene esa ruta.
      _fallo = e.status == 404 && _imgs.any((i) => i.esArchivo)
          ? T.pcSinArchivos
          : '${T.noSeSubio}: ${e.message}';
    } catch (_) {
      _fallo = T.noSeSubio;
    }
    if (mounted) setState(() => _subiendo = false);
  }

  Widget _opcion(
    Key key,
    IconData icono,
    String titulo,
    String? nota,
    VoidCallback? alTocar,
  ) => InkWell(
    key: key,
    onTap: alTocar,
    borderRadius: BorderRadius.circular(10),
    child: Container(
      constraints: const BoxConstraints(minHeight: 52),
      padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 6),
      child: Row(
        children: [
          Icon(icono, color: alTocar == null ? C.mute : C.accent),
          const SizedBox(width: 14),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              mainAxisSize: MainAxisSize.min,
              children: [
                Text(titulo),
                if (nota != null)
                  Text(nota, style: TextStyle(color: C.mute, fontSize: 12)),
              ],
            ),
          ),
        ],
      ),
    ),
  );

  /// Micrófono al costado de la caja. Mientras se graba o se pasa a texto, lo reemplaza la banda de abajo.
  Widget _botonMicrofono() => Padding(
    padding: const EdgeInsets.only(left: 8),
    child: Material(
      color: C.raised,
      shape: const CircleBorder(),
      child: IconButton(
        key: const Key('mic-grabar'),
        tooltip: T.dictarEnLaCaja,
        onPressed: _subiendo ? null : _dictado!.iniciar,
        icon: Icon(Icons.mic_none, color: C.accent),
      ),
    ),
  );

  /// Un archivo que no es imagen: ícono y nombre en una ficha del mismo alto que las miniaturas.
  Widget _ficha(ArchivoImagen f) => Container(
    width: 120,
    height: 64,
    padding: const EdgeInsets.all(8),
    decoration: BoxDecoration(
      color: C.raised,
      borderRadius: BorderRadius.circular(8),
    ),
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      mainAxisAlignment: MainAxisAlignment.center,
      children: [
        Icon(Icons.description_outlined, size: 20, color: C.accent),
        const SizedBox(height: 2),
        Text(
          f.nombre,
          maxLines: 1,
          overflow: TextOverflow.ellipsis,
          style: const TextStyle(fontSize: 11),
        ),
      ],
    ),
  );

  Widget _miniatura(ArchivoImagen img) => Stack(
    key: Key('img-${img.nombre}'),
    clipBehavior: Clip.none,
    children: [
      if (img.esArchivo)
        _ficha(img)
      else
        ClipRRect(
          borderRadius: BorderRadius.circular(8),
          child: Image.memory(
            Uint8List.fromList(img.bytes),
            width: 64,
            height: 64,
            fit: BoxFit.cover,
            // Una imagen que no se puede mostrar sigue pudiéndose enviar: solo cambia la vista previa.
            errorBuilder: (_, _, _) => Container(
              width: 64,
              height: 64,
              color: C.raised,
              child: Icon(Icons.image_outlined, color: C.mute),
            ),
          ),
        ),
      Positioned(
        top: -6,
        right: -6,
        child: GestureDetector(
          onTap: _subiendo
              ? null
              : () => setState(() {
                  _imgs.remove(img);
                  _rutas.remove(img);
                }),
          child: Semantics(
            label: T.quitarImagen,
            button: true,
            child: Container(
              width: 22,
              height: 22,
              decoration: BoxDecoration(
                color: C.surface,
                shape: BoxShape.circle,
              ),
              child: Icon(Icons.close, size: 14, color: C.fg),
            ),
          ),
        ),
      ),
    ],
  );

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    final grabando = _dictado?.etapa == EtapaDictado.grabando;
    final pasando = _dictado?.etapa == EtapaDictado.transcribiendo;
    final ocupado = _subiendo || grabando || pasando;
    return SafeArea(
      child: Padding(
        padding: const EdgeInsets.fromLTRB(16, 16, 16, 12),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Row(
              children: [
                Expanded(child: Text(T.adjuntar, style: tt.titleMedium)),
                if (_imgs.isNotEmpty)
                  Text(
                    T.imagenesN(_imgs.length, maxImagenes),
                    key: const Key('contador-imagenes'),
                    style: tt.bodySmall,
                  ),
              ],
            ),
            const SizedBox(height: 12),
            if (_imgs.isNotEmpty) ...[
              SizedBox(
                height: 74,
                child: ListView(
                  scrollDirection: Axis.horizontal,
                  clipBehavior: Clip.none,
                  children: [
                    for (final i in _imgs)
                      Padding(
                        padding: const EdgeInsets.only(right: 10, top: 6),
                        child: _miniatura(i),
                      ),
                  ],
                ),
              ),
              const SizedBox(height: 8),
            ],
            // Una opción debajo de la otra, de 52 px: se alcanza con el pulgar y no se confunde cuál es cuál.
            if (_lugar > 0) ...[
              _opcion(
                const Key('adjuntar-archivo'),
                Icons.attach_file,
                T.archivo,
                T.archivoNota,
                ocupado
                    ? null
                    : () => _sumar(() => _una(widget.selector.archivo)),
              ),
              _opcion(
                const Key('adjuntar-galeria'),
                Icons.photo_library_outlined,
                _imgs.isEmpty ? T.galeria : T.agregarMasImagenes,
                null,
                ocupado
                    ? null
                    : () => _sumar(() => widget.selector.galeriaVarias(_lugar)),
              ),
              _opcion(
                const Key('adjuntar-camara'),
                Icons.photo_camera_outlined,
                T.camara,
                null,
                ocupado
                    ? null
                    : () => _sumar(() => _una(widget.selector.camara)),
              ),
            ],
            if (_imgs.isNotEmpty) ...[
              const SizedBox(height: 12),
              // Grabar y pasar a texto comparten la franja: el resto de la hoja no se mueve.
              if (grabando || pasando)
                BandaDictado(
                  grabando: grabando,
                  segundos: _dictado!.segundos,
                  alParar: _dictado!.detener,
                )
              else
                Row(
                  crossAxisAlignment: CrossAxisAlignment.end,
                  children: [
                    Expanded(
                      child: TextField(
                        key: const Key('texto-imagenes'),
                        controller: _texto,
                        minLines: 1,
                        maxLines: 4,
                        decoration: const InputDecoration(
                          hintText: T.acompanar,
                          isDense: true,
                        ),
                      ),
                    ),
                    if (_dictado != null) _botonMicrofono(),
                  ],
                ),
              if (_fallo != null)
                Padding(
                  padding: const EdgeInsets.only(top: 8),
                  child: Text(
                    _fallo!,
                    key: const Key('fallo-envio'),
                    style: tt.bodySmall?.copyWith(color: C.bad),
                  ),
                ),
              if (_dictado?.etapa == EtapaDictado.error)
                Padding(
                  padding: const EdgeInsets.only(top: 6),
                  child: Text(
                    _dictado!.error ?? '',
                    style: tt.bodySmall?.copyWith(color: C.bad),
                  ),
                ),
              const SizedBox(height: 14),
              Row(
                children: [
                  Expanded(
                    child: OutlinedButton(
                      onPressed: _subiendo
                          ? null
                          : () => Navigator.of(context).pop(),
                      child: const Text(T.cancelar),
                    ),
                  ),
                  const SizedBox(width: 10),
                  Expanded(
                    child: FilledButton(
                      key: const Key('enviar-imagenes'),
                      onPressed: ocupado ? null : _enviar,
                      child: Text(_subiendo ? T.subiendo : T.enviar),
                    ),
                  ),
                ],
              ),
            ],
          ],
        ),
      ),
    );
  }
}
