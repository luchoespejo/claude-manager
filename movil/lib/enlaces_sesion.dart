import 'modelos.dart';

enum TipoEnlace { url, archivo }

/// Algo que se mencionó en la conversación y que vale la pena tener a mano: una dirección web o un archivo.
class EnlaceSesion {
  const EnlaceSesion(this.tipo, this.valor, {this.rel});

  final TipoEnlace tipo;

  /// La dirección completa, o la ruta tal como se escribió en el chat.
  final String valor;

  /// Solo en archivos que están dentro de la carpeta de la sesión: la ruta relativa a ella. Es lo único que el servidor
  /// entrega al celular; los de afuera (el scratchpad de `/tmp`, por ejemplo) solo se pueden copiar o pedir que se guarden
  /// en la carpeta.
  final String? rel;

  bool get abrible => tipo == TipoEnlace.archivo && rel != null;

  /// Lo que se muestra como título: el nombre del archivo, o el sitio de la dirección.
  String get titulo {
    if (tipo == TipoEnlace.archivo) return valor.split('/').last;
    final u = Uri.tryParse(valor);
    if (u == null || u.host.isEmpty) return valor;
    final ruta = u.path == '/' ? '' : u.path;
    return '${u.host}$ruta';
  }
}

/// Las partes de una dirección no pueden terminar en la puntuación de la oración que la contiene.
String _sinPuntuacionFinal(String s) =>
    s.replaceFirst(RegExp(r'''[.,;:!?'"`]+$'''), '');

final _url = RegExp(r'https?://[^\s<>"\)\]`]+');

/// Ruta absoluta con extensión (`/tmp/x/mensaje.md`). No toma las de la API (`/api/state`): no tienen extensión.
final _rutaAbsoluta = RegExp(
  r'(?<![\w/.:~@-])(/(?:[\w.@+\-]+/)*[\w@+\-][\w.@+\-]*\.[A-Za-z0-9]{1,8})(?![\w/])',
);

/// Ruta relativa con carpeta y una extensión conocida (`docs/ARQUITECTURA.md`). Sin la lista de extensiones, cualquier
/// «y/o.» o «a/b.c» de una oración parecería un archivo.
const _extensiones =
    'md|txt|json|yaml|yml|toml|csv|html|css|js|ts|tsx|jsx|go|dart|py|cs|sql|sh|xml|png|jpe?g|gif|webp|pdf|log|diff|patch';
final _rutaRelativa = RegExp(
  '(?<![\\w/.:~@-])((?:[\\w.\\-]+/)+[\\w.\\-]+\\.(?:$_extensiones))(?![\\w/])',
  caseSensitive: false,
);

/// Herramientas cuyo texto es la ruta del archivo que tocaron.
const _escritoras = {'Write', 'Edit', 'MultiEdit', 'NotebookEdit'};

/// Todo lo que se mencionó en la conversación: direcciones y archivos, lo más nuevo primero y sin repetir. `cwd` es la
/// carpeta de la sesión; con ella se sabe qué archivos se pueden abrir desde el celular.
List<EnlaceSesion> extraerEnlaces(
  List<Mensaje> mensajes, {
  required String cwd,
}) {
  final raiz = cwd.endsWith('/') ? cwd : '$cwd/';
  final vistos = <String, EnlaceSesion>{};

  void archivo(String ruta) {
    if (vistos.containsKey(ruta)) return;
    String? rel;
    if (ruta.startsWith(raiz) && ruta.length > raiz.length) {
      rel = ruta.substring(raiz.length);
    } else if (!ruta.startsWith('/') && !ruta.startsWith('~')) {
      rel = ruta;
    }
    // Una ruta con «..» podría salirse de la carpeta; el servidor igual la rechazaría, pero acá ni se ofrece abrirla.
    if (rel != null && rel.split('/').contains('..')) rel = null;
    vistos[ruta] = EnlaceSesion(TipoEnlace.archivo, ruta, rel: rel);
  }

  void url(String u) {
    final limpia = _sinPuntuacionFinal(u);
    vistos.putIfAbsent(limpia, () => EnlaceSesion(TipoEnlace.url, limpia));
  }

  for (final m in mensajes.reversed) {
    if (m.rol == 'tool') {
      // El resumen de la herramienta se corta a 140 caracteres con «…»: una ruta cortada no sirve.
      if (_escritoras.contains(m.herramienta) &&
          m.texto.startsWith('/') &&
          !m.texto.endsWith('…')) {
        archivo(m.texto);
      }
      continue;
    }
    final texto = m.texto;
    for (final u in _url.allMatches(texto)) {
      url(u.group(0)!);
    }
    // Las rutas se buscan fuera de las direcciones: el camino de una URL no es un archivo.
    final sinUrls = texto.replaceAll(_url, ' ');
    final rutas = <(int, String)>[
      for (final r in _rutaAbsoluta.allMatches(sinUrls)) (r.start, r.group(1)!),
      for (final r in _rutaRelativa.allMatches(sinUrls)) (r.start, r.group(1)!),
    ]..sort((a, b) => a.$1.compareTo(b.$1));
    for (final r in rutas) {
      archivo(_sinPuntuacionFinal(r.$2));
    }
  }
  return vistos.values.toList();
}
