import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import '../api.dart';
import '../controlador.dart';
import '../modelos.dart';
import '../textos.dart';
import '../theme.dart';
import '../widgets.dart';

/// Hoja con las acciones de una sesión. Devuelve qué hizo para que la pantalla reaccione: bifurcar abre la sesión nueva
/// y cerrar vuelve a la lista. Todo lo demás se refleja solo, porque el controlador vuelve a pedir el estado.
enum ResultadoMenu { nada, cerrada, bifurcada }

class AccionMenu {
  AccionMenu(this.resultado, [this.sesionNueva]);

  final ResultadoMenu resultado;
  final String? sesionNueva;
}

/// Al cerrar una sesión con worktree: ¿se borra también? Mira antes qué hay adentro (cambios sin commitear, commits sin
/// subir) y, si hay algo, el botón avisa que se pierde. Devuelve null si se canceló. Una sesión sin worktree (o con la
/// carpeta ya borrada) no pregunta nada.
Future<({bool borrar, bool forzar})?> preguntarWorktree(
  BuildContext context,
  Controlador c,
  Sesion s,
) async {
  const dejar = (borrar: false, forzar: false);
  if (!s.tieneWorktree) return dejar;
  final e = await c.estadoWorktree(s.id);
  if (e == null || !e.existe) return dejar;
  if (!context.mounted) return null;
  final r = await showDialog<String>(
    context: context,
    builder: (d) => AlertDialog(
      title: const Text(T.worktreeTitulo),
      content: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text('${s.rotulo} · ${e.rama}'),
          const SizedBox(height: 4),
          Text(s.worktreeRuta, style: Theme.of(d).textTheme.bodySmall),
          const SizedBox(height: 10),
          Text(
            e.pendiente
                ? T.worktreePendiente(e.sinCommitear, e.sinSubir)
                : T.worktreeLimpio,
            key: const Key('worktree-estado'),
            style: TextStyle(color: e.pendiente ? C.bad : C.mute),
          ),
        ],
      ),
      actions: [
        TextButton(
          onPressed: () => Navigator.of(d).pop('cancelar'),
          style: TextButton.styleFrom(foregroundColor: C.mute),
          child: const Text(T.cancelar),
        ),
        TextButton(
          key: const Key('worktree-dejar'),
          onPressed: () => Navigator.of(d).pop('dejar'),
          child: const Text(T.worktreeDejar),
        ),
        FilledButton(
          key: const Key('worktree-borrar'),
          onPressed: () => Navigator.of(d).pop('borrar'),
          style: e.pendiente
              ? FilledButton.styleFrom(backgroundColor: C.bad, foregroundColor: Colors.white)
              : null,
          child: Text(e.pendiente ? T.worktreeBorrarIgual : T.worktreeBorrar),
        ),
      ],
    ),
  );
  return switch (r) {
    'dejar' => dejar,
    'borrar' => (borrar: true, forzar: e.pendiente),
    _ => null,
  };
}

Future<AccionMenu> mostrarMenuSesion(
  BuildContext context,
  Controlador c,
  Sesion s, {
  bool Function(String)? tecla,
}) async {
  final r = await showModalBottomSheet<AccionMenu>(
    context: context,
    backgroundColor: C.surface,
    isScrollControlled: true,
    builder: (_) => _Menu(controlador: c, sesion: s, tecla: tecla),
  );
  return r ?? AccionMenu(ResultadoMenu.nada);
}

class _Menu extends StatelessWidget {
  const _Menu({required this.controlador, required this.sesion, this.tecla});

  final Controlador controlador;
  final Sesion sesion;

  /// Manda una tecla de control a la terminal de Claude (la misma vía que el botón rojo del chat).
  final bool Function(String)? tecla;

  /// Corre una acción y, si falla, avisa sin cerrar la hoja. `alOk` decide qué devuelve la hoja si salió bien.
  Future<void> _hacer(
    BuildContext context,
    Future<AccionMenu> Function() accion,
  ) async {
    final nav = Navigator.of(context);
    final mensajes = ScaffoldMessenger.of(context);
    try {
      nav.pop(await accion());
    } catch (_) {
      mensajes.showSnackBar(const SnackBar(content: Text(T.noSePudo)));
    }
  }

  Future<void> _renombrar(BuildContext context) async {
    final nav = Navigator.of(context);
    final nombre = await showDialog<String>(
      context: context,
      builder: (_) => _PedirNombre(inicial: sesion.nombre),
    );
    if (nombre == null ||
        nombre.trim().isEmpty ||
        nombre.trim() == sesion.nombre) {
      return;
    }
    if (!context.mounted) return;
    try {
      await controlador.renombrar(sesion.id, nombre.trim());
      nav.pop(AccionMenu(ResultadoMenu.nada));
    } catch (_) {
      if (context.mounted) {
        ScaffoldMessenger.of(context)
            .showSnackBar(const SnackBar(content: Text(T.noSePudo)));
      }
    }
  }

  Future<void> _mover(BuildContext context) async {
    final nav = Navigator.of(context);
    final destino = await showDialog<String>(
      context: context,
      builder: (_) => SimpleDialog(
        title: const Text(T.menuMover),
        children: [
          for (final w in controlador.estado?.workspaces ?? const <Workspace>[])
            SimpleDialogOption(
              onPressed: () => Navigator.of(context).pop(w.id),
              child: Text(w.nombre + (w.id == sesion.workspace ? '  ✓' : '')),
            ),
        ],
      ),
    );
    if (destino == null || destino == sesion.workspace) return;
    if (!context.mounted) return;
    try {
      await controlador.moverA(sesion.id, destino);
      nav.pop(AccionMenu(ResultadoMenu.nada));
    } catch (_) {
      if (context.mounted) {
        ScaffoldMessenger.of(context)
            .showSnackBar(const SnackBar(content: Text(T.noSePudo)));
      }
    }
  }

  /// Copia la carpeta de la sesión tal como está en la PC, para pegarla en otra conversación como referencia.
  Future<void> _copiarRepo(BuildContext context) async {
    final nav = Navigator.of(context);
    final mensajes = ScaffoldMessenger.of(context);
    await Clipboard.setData(ClipboardData(text: sesion.cwd));
    nav.pop(AccionMenu(ResultadoMenu.nada));
    mensajes.showSnackBar(const SnackBar(content: Text(T.rutaCopiada)));
  }

  Future<void> _reiniciar(BuildContext context) async {
    final ok = await confirmarAccion(
      context,
      titulo: T.confirmarReiniciar,
      detalle: T.confirmarReiniciarDetalle,
      accion: T.menuReiniciar,
    );
    if (!ok || !context.mounted) return;
    await _hacer(context, () async {
      await controlador.reiniciar(sesion.id);
      return AccionMenu(ResultadoMenu.nada);
    });
  }

  Future<void> _cerrar(BuildContext context) async {
    final ok = await confirmarAccion(
      context,
      titulo: T.confirmarCerrar,
      detalle: T.confirmarCerrarDetalle,
      accion: T.cerrar,
    );
    if (!ok || !context.mounted) return;
    final wt = await preguntarWorktree(context, controlador, sesion);
    if (wt == null || !context.mounted) return;
    final nav = Navigator.of(context);
    final mensajes = ScaffoldMessenger.of(context);
    try {
      final quedo = await controlador.cerrar(
        sesion.id,
        borrarWorktree: wt.borrar,
        forzar: wt.forzar,
      );
      nav.pop(AccionMenu(ResultadoMenu.cerrada));
      if (quedo != null) {
        mensajes.showSnackBar(SnackBar(content: Text(T.worktreeQuedo(quedo))));
      } else if (wt.borrar) {
        mensajes.showSnackBar(const SnackBar(content: Text(T.worktreeBorrado)));
      }
    } on ApiError catch (e) {
      // Por ejemplo, otra sesión sigue abierta dentro del worktree: el motivo lo dice la PC.
      mensajes.showSnackBar(
        SnackBar(content: Text(e.message.isEmpty ? T.noSePudo : e.message)),
      );
    } catch (_) {
      mensajes.showSnackBar(const SnackBar(content: Text(T.noSePudo)));
    }
  }

  @override
  Widget build(BuildContext context) => SafeArea(
    child: Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        const SizedBox(height: 8),
        // Solo mientras trabaja y con el chat conectado. Se manda UNA vez: dos Ctrl+C seguidos hacen salir a Claude Code.
        if (sesion.estado == 'working' && tecla != null) ...[
          _Opcion(
            Icons.pause_circle_outline,
            T.menuInterrumpir,
            T.menuInterrumpirDetalle,
            () {
              tecla!('esc');
              Navigator.of(context).pop(AccionMenu(ResultadoMenu.nada));
            },
          ),
          _Opcion(
            Icons.cancel_outlined,
            T.menuCancelarCtrlC,
            T.menuCancelarCtrlCDetalle,
            () async {
              // Se confirma antes de mandar: Ctrl+C corta lo que Claude está haciendo y no se puede retomar a mitad.
              if (!await confirmarAccion(
                context,
                titulo: T.confirmarCtrlC,
                detalle: T.confirmarCtrlCDetalle,
                accion: T.menuCancelarCtrlC,
              )) {
                return;
              }
              tecla!('ctrlc');
              if (context.mounted) Navigator.of(context).pop(AccionMenu(ResultadoMenu.nada));
            },
          ),
        ],
        _Opcion(
          Icons.edit_outlined,
          T.menuRenombrar,
          null,
          () => _renombrar(context),
        ),
        _Opcion(
          Icons.restart_alt,
          T.menuReiniciar,
          T.menuReiniciarDetalle,
          () => _reiniciar(context),
        ),
        if (sesion.tipo == 'claude')
          _Opcion(
            Icons.call_split,
            T.menuBifurcar,
            T.menuBifurcarDetalle,
            () => _hacer(context, () async {
              final id = await controlador.bifurcar(sesion.id);
              return AccionMenu(ResultadoMenu.bifurcada, id);
            }),
          ),
        _Opcion(
          Icons.drive_file_move_outlined,
          T.menuMover,
          null,
          () => _mover(context),
        ),
        if (sesion.cwd.isNotEmpty)
          _Opcion(
            Icons.content_copy_outlined,
            T.menuCopiarRepo,
            sesion.cwd,
            () => _copiarRepo(context),
          ),
        _Opcion(
          Icons.power_settings_new,
          T.menuCerrar,
          T.menuCerrarDetalle,
          () => _cerrar(context),
          peligro: true,
        ),
        const SizedBox(height: 8),
      ],
    ),
  );
}

class _Opcion extends StatelessWidget {
  const _Opcion(
    this.icono,
    this.titulo,
    this.detalle,
    this.alTocar, {
    this.peligro = false,
  });

  final IconData icono;
  final String titulo;
  final String? detalle;
  final VoidCallback alTocar;
  final bool peligro;

  @override
  Widget build(BuildContext context) => ListTile(
    minTileHeight: 52,
    leading: Icon(icono, color: peligro ? C.bad : C.mute, size: 20),
    title: Text(titulo, style: TextStyle(color: peligro ? C.bad : C.fg)),
    subtitle: detalle == null
        ? null
        : Text(detalle!, style: Theme.of(context).textTheme.bodySmall),
    onTap: alTocar,
  );
}

class _PedirNombre extends StatefulWidget {
  const _PedirNombre({required this.inicial});

  final String inicial;

  @override
  State<_PedirNombre> createState() => _PedirNombreState();
}

class _PedirNombreState extends State<_PedirNombre> {
  late final _c = TextEditingController(text: widget.inicial);

  @override
  void dispose() {
    _c.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => AlertDialog(
    title: const Text(T.menuRenombrar),
    content: TextField(
      controller: _c,
      autofocus: true,
      decoration: const InputDecoration(hintText: T.nombreSesion),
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
