import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import '../api.dart';
import '../chat.dart';
import '../enlaces.dart';
import '../enlaces_sesion.dart';
import '../idioma.dart';
import '../modelos.dart';
import '../textos.dart';
import '../theme.dart';
import 'sesion_archivos.dart';

/// La pestaña «Enlaces» de una sesión: las direcciones y archivos que se mencionaron en la conversación, juntos, para
/// abrirlos o copiarlos sin tener que buscarlos en el chat ni seleccionar texto largo a mano.
class PestanaEnlaces extends StatelessWidget {
  const PestanaEnlaces({
    super.key,
    required this.api,
    required this.chat,
    required this.sesion,
  });

  final Api api;
  final Chat chat;
  final Sesion sesion;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: chat,
    builder: (context, _) {
      final tt = Theme.of(context).textTheme;
      final enlaces = extraerEnlaces(chat.mensajes, cwd: sesion.cwd);
      if (enlaces.isEmpty) {
        return Center(
          child: Padding(
            padding: const EdgeInsets.symmetric(horizontal: 32),
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                Icon(Icons.link, size: 40, color: C.mute),
                const SizedBox(height: 12),
                Text(T.enlacesVacio, style: tt.titleMedium),
                const SizedBox(height: 6),
                Text(
                  T.enlacesVacioDetalle,
                  textAlign: TextAlign.center,
                  style: tt.bodySmall,
                ),
              ],
            ),
          ),
        );
      }
      return ListView.separated(
        padding: const EdgeInsets.only(bottom: 16),
        itemCount: enlaces.length,
        separatorBuilder: (_, _) => Divider(height: 1, color: C.line),
        itemBuilder: (context, i) {
          final e = enlaces[i];
          return ListTile(
            key: Key('enlace-$i'),
            dense: true,
            leading: Icon(_icono(e), size: 20, color: _color(e)),
            title: Text(e.titulo, maxLines: 1, overflow: TextOverflow.ellipsis),
            subtitle: Text(
              e.valor,
              maxLines: 2,
              overflow: TextOverflow.ellipsis,
              style: tt.bodySmall?.copyWith(fontFamily: 'monospace'),
            ),
            onTap: () => _tocar(context, e),
            onLongPress: () => _acciones(context, e),
          );
        },
      );
    },
  );

  IconData _icono(EnlaceSesion e) => switch ((e.tipo, e.abrible)) {
    (TipoEnlace.url, _) => Icons.link,
    (_, true) => Icons.description_outlined,
    _ => Icons.lock_outline,
  };

  Color _color(EnlaceSesion e) => e.tipo == TipoEnlace.url
      ? C.accent
      : e.abrible
      ? C.ok
      : C.mute;

  void _tocar(BuildContext context, EnlaceSesion e) {
    if (e.tipo == TipoEnlace.url) {
      mostrarHojaEnlace(context, e.valor);
    } else if (e.abrible) {
      _abrirArchivo(context, e);
    } else {
      _acciones(context, e);
    }
  }

  void _abrirArchivo(BuildContext context, EnlaceSesion e) {
    Navigator.of(context).push(
      MaterialPageRoute<void>(
        builder: (_) => Visor(api: api, sesionId: sesion.id, ruta: e.rel!),
      ),
    );
  }

  /// Lo que se puede hacer con uno: abrirlo o copiarlo, y si es un archivo de afuera de la carpeta, pedirle a Claude que
  /// deje una copia adentro (en `.docs.tmp/`) para poder verlo desde el celular.
  Future<void> _acciones(BuildContext context, EnlaceSesion e) {
    final mensajes = ScaffoldMessenger.of(context);
    return showModalBottomSheet<void>(
      context: context,
      backgroundColor: C.surface,
      builder: (hoja) => SafeArea(
        child: Padding(
          padding: const EdgeInsets.fromLTRB(16, 16, 16, 12),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              SelectableText(
                e.valor,
                style: TextStyle(
                  fontFamily: 'monospace',
                  fontSize: 12,
                  color: C.accent,
                ),
              ),
              if (e.tipo == TipoEnlace.archivo && !e.abrible) ...[
                const SizedBox(height: 8),
                Text(
                  T.enlaceFueraDeCarpeta,
                  style: TextStyle(color: C.mute, fontSize: 12),
                ),
              ],
              const SizedBox(height: 14),
              if (e.abrible)
                _Accion(
                  icono: Icons.description_outlined,
                  texto: T.abrir,
                  alTocar: () {
                    Navigator.of(hoja).pop();
                    _abrirArchivo(context, e);
                  },
                ),
              if (e.tipo == TipoEnlace.url)
                _Accion(
                  icono: Icons.open_in_new,
                  texto: T.abrir,
                  alTocar: () {
                    Navigator.of(hoja).pop();
                    abrirEnNavegador(Uri.parse(e.valor));
                  },
                ),
              _Accion(
                icono: Icons.copy,
                texto: e.tipo == TipoEnlace.url ? T.copiar : T.copiarRuta,
                alTocar: () async {
                  Navigator.of(hoja).pop();
                  await Clipboard.setData(ClipboardData(text: e.valor));
                  mensajes.showSnackBar(
                    SnackBar(
                      content: Text(
                        e.tipo == TipoEnlace.url
                            ? T.enlaceCopiado
                            : T.rutaCopiada,
                      ),
                    ),
                  );
                },
              ),
              if (e.tipo == TipoEnlace.archivo && !e.abrible)
                _Accion(
                  icono: Icons.drive_file_move_outline,
                  texto: T.guardarEnDocs,
                  alTocar: () {
                    Navigator.of(hoja).pop();
                    chat.enviar(pedirCopiaEnCarpetaTemporal(e.valor));
                    mensajes.showSnackBar(
                      SnackBar(content: Text(T.copiaPedida)),
                    );
                  },
                ),
            ],
          ),
        ),
      ),
    );
  }
}

/// Carpeta de la sesión donde Claude deja las copias. Es descartable: se puede borrar entera sin perder nada, y por eso no
/// va en `docs/`, que suele ser parte del repositorio.
const carpetaCopias = '.docs.tmp';

/// El mensaje que se le manda a Claude para que deje una copia del archivo dentro de la carpeta de la sesión. Es un pedido
/// común en el chat: Claude lo hace con sus herramientas y después menciona la nueva ruta, que ya se puede abrir. Se le pide
/// también que la carpeta quede fuera de git (`.git/info/exclude` es local, no se sube) para que nunca entre en un commit.
String pedirCopiaEnCarpetaTemporal(String ruta) {
  final nombre = ruta.split('/').last;
  return tr(
    'Copiá el archivo $ruta a $carpetaCopias/$nombre (creá la carpeta si no existe y, si hay un repositorio git, '
        'agregá $carpetaCopias/ a .git/info/exclude si todavía no está) para que pueda abrirlo desde el celular. Solo '
        'copialo: no cambies nada más ni hagas commit.',
    'Copy the file $ruta to $carpetaCopias/$nombre (create the folder if it doesn\'t exist and, if there is a git repository, '
        'add $carpetaCopias/ to .git/info/exclude if it isn\'t there yet) so I can open it from my phone. Just copy it: '
        'don\'t change anything else or commit.',
  );
}

class _Accion extends StatelessWidget {
  const _Accion({
    required this.icono,
    required this.texto,
    required this.alTocar,
  });

  final IconData icono;
  final String texto;
  final VoidCallback alTocar;

  @override
  Widget build(BuildContext context) => ListTile(
    contentPadding: EdgeInsets.zero,
    dense: true,
    leading: Icon(icono, size: 20, color: C.accent),
    title: Text(texto),
    onTap: alTocar,
  );
}
