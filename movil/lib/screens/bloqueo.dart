import 'package:flutter/material.dart';

import '../seguridad.dart';
import '../textos.dart';
import '../theme.dart';

/// Tapa la app hasta que la persona se identifique con la huella. Cuando `activo` es falso deja pasar sin pedir nada.
/// Vuelve a bloquear si la app estuvo un rato en segundo plano.
///
/// Va por fuera del Navigator (`MaterialApp.builder`): adentro de una pantalla, lo que se abre encima (una sesión, un
/// diálogo) quedaba a la vista. Lo tapado sigue montado, así al destapar se vuelve a la misma pantalla y con el borrador.
class Bloqueo extends StatefulWidget {
  const Bloqueo({
    super.key,
    required this.seguridad,
    required this.activo,
    required this.child,
    this.lista = true,
    this.alDestapar,
    this.gracia = const Duration(seconds: 60),
  });

  final Seguridad seguridad;
  final bool Function() activo;
  final Widget child;

  /// Falso mientras se lee lo guardado: recién ahí se sabe si hay que bloquear, y se decide en el mismo cuadro.
  final bool lista;
  final VoidCallback? alDestapar;

  /// Cuánto puede estar la app en segundo plano antes de volver a pedir la huella: salir un segundo a otra app no debería bloquear.
  final Duration gracia;

  @override
  State<Bloqueo> createState() => _BloqueoState();
}

class _BloqueoState extends State<Bloqueo> with WidgetsBindingObserver {
  late bool _bloqueada = widget.lista && widget.activo();
  DateTime? _salio;
  bool _pidiendo = false;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    if (_bloqueada) _pedir();
  }

  @override
  void didUpdateWidget(Bloqueo vieja) {
    super.didUpdateWidget(vieja);
    if (widget.lista && !vieja.lista && widget.activo()) {
      _bloqueada = true;
      _pedir();
    }
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    super.dispose();
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState estado) {
    if (estado == AppLifecycleState.paused) _salio = DateTime.now();
    // «inactive» también ocurre mientras se muestra la ventana de la huella: solo «resumed» decide.
    if (estado == AppLifecycleState.resumed && !_pidiendo) {
      final fuera = _salio == null
          ? Duration.zero
          : DateTime.now().difference(_salio!);
      _salio = null;
      if (widget.activo() && fuera >= widget.gracia) {
        // Con el foco puesto, el teclado quedaría abierto y se seguiría escribiendo en lo tapado.
        FocusManager.instance.primaryFocus?.unfocus();
        setState(() => _bloqueada = true);
        _pedir();
      }
    }
  }

  Future<void> _pedir() async {
    if (_pidiendo) return;
    _pidiendo = true;
    final ok = await widget.seguridad.huella.pedir(T.confirmaHuella);
    _pidiendo = false;
    if (!ok || !mounted) return;
    setState(() => _bloqueada = false);
    widget.alDestapar?.call();
  }

  @override
  Widget build(BuildContext context) {
    return Stack(
      fit: StackFit.expand,
      children: [
        ExcludeFocus(
          excluding: _bloqueada,
          child: Offstage(offstage: _bloqueada, child: widget.child),
        ),
        if (_bloqueada) _tapa(context),
      ],
    );
  }

  // Material y no Scaffold: un Scaffold de acá arriba mostraría también los avisos (SnackBar) de lo que está tapado.
  Widget _tapa(BuildContext context) => Material(
    color: C.bg,
    child: SafeArea(
      child: Center(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Icon(Icons.lock_outline, size: 40, color: C.mute),
            const SizedBox(height: 12),
            Text(T.bloqueada, style: Theme.of(context).textTheme.titleMedium),
            const SizedBox(height: 16),
            FilledButton(onPressed: _pedir, child: Text(T.desbloquear)),
          ],
        ),
      ),
    ),
  );
}
