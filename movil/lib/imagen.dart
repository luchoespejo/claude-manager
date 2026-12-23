import 'package:file_picker/file_picker.dart';
import 'package:image_picker/image_picker.dart';

import 'api.dart';

class ArchivoImagen {
  ArchivoImagen({required this.nombre, required this.bytes});

  final String nombre;
  final List<int> bytes;

  /// Lo que no es una imagen (PDF, CSV, texto…): se sube por otro camino y en la hoja se ve como una ficha con su nombre.
  bool get esArchivo => !_extImagen.hasMatch(nombre);

  /// «93 KB», «1,4 MB».
  String get tamano {
    final kb = bytes.length / 1024;
    if (kb < 1024) return '${kb.round()} KB';
    return '${(kb / 1024).toStringAsFixed(1).replaceAll('.', ',')} MB';
  }
}

final _extImagen = RegExp(r'\.(png|jpe?g|gif|webp)$', caseSensitive: false);

/// Extensiones que la PC acepta como archivo adjunto (las mismas que `attachExts` en input.go) y su tope de tamaño.
const extensionesArchivo = [
  'pdf',
  'txt',
  'md',
  'csv',
  'tsv',
  'json',
  'xml',
  'yml',
  'yaml',
  'log',
  'sql', //
  'html', 'htm', 'docx', 'xlsx', 'pptx',
];
const maxArchivoBytes = 15 * 1024 * 1024;

/// Cuántas imágenes entran en un mismo mensaje. Cada una se achica a ~2048 px antes de subir, así que 6 siguen siendo
/// livianas incluso por datos móviles.
const maxImagenes = 6;

/// De dónde sale la imagen. Se separa de `image_picker` para probar el envío sin cámara ni galería.
abstract class Selector {
  Future<ArchivoImagen?> camara();
  Future<ArchivoImagen?> galeria();

  /// Varias de la galería de una vez, hasta [limite]. Lista vacía si se cancela.
  Future<List<ArchivoImagen>> galeriaVarias(int limite);

  /// Un archivo cualquiera del teléfono (Descargas, Drive…). Null si se cancela.
  Future<ArchivoImagen?> archivo();
}

class SelectorReal implements Selector {
  final _p = ImagePicker();

  // Se achica antes de subir: una foto de 12 MP no aporta nada a Claude y por datos móviles tarda.
  Future<ArchivoImagen?> _tomar(ImageSource fuente) async {
    final x = await _p.pickImage(
      source: fuente,
      maxWidth: 2048,
      maxHeight: 2048,
      imageQuality: 85,
    );
    if (x == null) return null;
    return ArchivoImagen(nombre: x.name, bytes: await x.readAsBytes());
  }

  @override
  Future<ArchivoImagen?> camara() => _tomar(ImageSource.camera);

  @override
  Future<ArchivoImagen?> galeria() => _tomar(ImageSource.gallery);

  @override
  Future<ArchivoImagen?> archivo() => elegirArchivo();

  @override
  Future<List<ArchivoImagen>> galeriaVarias(int limite) async {
    final xs = await _p.pickMultiImage(
      maxWidth: 2048,
      maxHeight: 2048,
      imageQuality: 85,
      limit: limite,
    );
    return [
      for (final x in xs.take(limite))
        ArchivoImagen(nombre: x.name, bytes: await x.readAsBytes()),
    ];
  }
}

/// Explorador de archivos del sistema, filtrado a lo que la PC acepta.
extension on SelectorReal {
  Future<ArchivoImagen?> elegirArchivo() async {
    final f = await FilePicker.pickFile(
      type: FileType.custom,
      allowedExtensions: extensionesArchivo,
    );
    if (f == null) return null;
    return ArchivoImagen(nombre: f.name, bytes: await f.readAsBytes());
  }
}

/// Sube la imagen a la PC y devuelve la ruta donde quedó. Esa ruta es lo que se escribe en el chat: Claude la adjunta
/// sola al verla en el mensaje.
Future<String> subirImagen(Api api, String sesionId, ArchivoImagen img) async {
  final j = await api.enviarBytes(
    '/api/sessions/$sesionId/image',
    img.bytes,
    'application/octet-stream',
  ) as Map<String, dynamic>;
  return j['path'] as String;
}

/// Sube un archivo a la PC y devuelve la ruta donde quedó. El nombre viaja aparte: la PC lo limpia y valida la extensión.
Future<String> subirArchivo(Api api, String sesionId, ArchivoImagen f) async {
  final j = await api.enviarBytes(
    '/api/sessions/$sesionId/attach?name=${Uri.encodeQueryComponent(f.nombre)}',
    f.bytes,
    'application/octet-stream',
  ) as Map<String, dynamic>;
  return j['path'] as String;
}
