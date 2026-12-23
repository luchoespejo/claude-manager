import 'package:flutter/material.dart';

import '../seguridad.dart';
import '../textos.dart';
import '../theme.dart';

/// Tapa la app hasta que la persona se identifique con la huella. Cuando `activo` es falso deja pasar sin pedir nada.
/// Vuelve a bloquear si la app estuvo un rato en segundo plano.
class Bloqueo extends StatefulWidget {
  const Bloqueo({
    super.key,
    required this.seguridad,
    required this.activo,
    required this.child,
    this.gracia = const Duration(seconds: 60),
  });

  final Seguridad seguridad;
  final bool Function() activo;
  final Widget child;

  /// Cuánto puede estar la app en segundo plano antes de volver a pedir la huella: salir un segundo a otra app no debería bloquear.
  final Duration gracia;

  @override
  State<Bloqueo> createState() => _BloqueoState();
}

class _BloqueoState extends State<Bloqueo> with WidgetsBindingObserver {
  late bool _bloqueada = widget.activo();
  DateTime? _salio;
  bool _pidiendo = false;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    if (_bloqueada) _pedir();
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
    if (ok && mounted) setState(() => _bloqueada = false);
  }

  @override
  Widget build(BuildContext context) {
    if (!_bloqueada) return widget.child;
    return Scaffold(
      body: SafeArea(
        child: Center(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              Icon(Icons.lock_outline, size: 40, color: C.mute),
              const SizedBox(height: 12),
              Text(T.bloqueada, style: Theme.of(context).textTheme.titleMedium),
              const SizedBox(height: 16),
              FilledButton(onPressed: _pedir, child: const Text(T.desbloquear)),
            ],
          ),
        ),
      ),
    );
  }
}
