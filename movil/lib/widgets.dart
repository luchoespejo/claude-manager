import 'package:flutter/material.dart';

import 'api.dart' show ApiError;
import 'textos.dart';
import 'theme.dart';

/// Pide algo al servidor y muestra cargando, el resultado o el error con «Reintentar». Lo usan las pestañas de solo
/// lectura (archivos, git, historial), que todas hacen lo mismo: una consulta y dibujar la respuesta.
class Carga<R> extends StatefulWidget {
  const Carga({
    super.key,
    required this.pedir,
    required this.dibujar,
    this.avisos,
  }) : dibujarConRecarga = null;

  /// Igual que [Carga], pero a `dibujar` le llega `recargar`: sirve para el gesto de arrastrar y soltar. Pide de
  /// nuevo sin tapar lo que ya se ve con el círculo de carga.
  const Carga.conRecarga({
    super.key,
    required this.pedir,
    required this.dibujarConRecarga,
    this.avisos,
  }) : dibujar = null;

  final Future<R> Function() pedir;
  final Widget Function(BuildContext, R)? dibujar;
  final Widget Function(BuildContext, R, Future<void> Function())?
  dibujarConRecarga;

  /// Cuando avisa (por ejemplo, el servidor dice que algo cambió) se vuelve a pedir en silencio: lo que ya se
  /// ve queda en pantalla hasta que llega lo nuevo, y si el pedido falla no se reemplaza por un error.
  final Listenable? avisos;

  @override
  State<Carga<R>> createState() => _CargaState<R>();
}

class _CargaState<R> extends State<Carga<R>> {
  late Future<R> _f = widget.pedir();
  R? _dato;
  bool _hayDato = false;
  int _vuelta = 0;

  @override
  void initState() {
    super.initState();
    widget.avisos?.addListener(_recargar);
  }

  @override
  void didUpdateWidget(Carga<R> old) {
    super.didUpdateWidget(old);
    if (old.avisos != widget.avisos) {
      old.avisos?.removeListener(_recargar);
      widget.avisos?.addListener(_recargar);
    }
  }

  @override
  void dispose() {
    widget.avisos?.removeListener(_recargar);
    super.dispose();
  }

  /// Vuelve a pedir sin pasar por el círculo de carga. Si llegan varios avisos seguidos, solo vale el último
  /// pedido (`_vuelta`): una respuesta lenta vieja no pisa a una más nueva.
  Future<void> _recargar() async {
    final mia = ++_vuelta;
    try {
      final nuevo = await widget.pedir();
      if (!mounted || mia != _vuelta) return;
      setState(() {
        _dato = nuevo;
        _hayDato = true;
        _f = Future<R>.value(nuevo);
      });
    } catch (_) {
      // se queda lo que había; el botón de reintentar sigue en el estado de error inicial
    }
  }

  Widget _dibujar(BuildContext context, R d) => widget.dibujarConRecarga != null
      ? widget.dibujarConRecarga!(context, d, _recargar)
      : widget.dibujar!(context, d);

  @override
  Widget build(BuildContext context) => FutureBuilder<R>(
    future: _f,
    builder: (context, snap) {
      if (snap.connectionState != ConnectionState.done) {
        if (_hayDato) return _dibujar(context, _dato as R);
        return const Center(child: CircularProgressIndicator(strokeWidth: 2));
      }
      if (snap.hasError) {
        final e = snap.error;
        return Center(
          child: Padding(
            padding: const EdgeInsets.symmetric(horizontal: 32),
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                Text(
                  e is ApiError ? e.message : T.sinConexionPc,
                  textAlign: TextAlign.center,
                  style: Theme.of(context).textTheme.bodySmall,
                ),
                const SizedBox(height: 12),
                OutlinedButton(
                  onPressed: () {
                    setState(() {
                      _hayDato = false;
                      _f = widget.pedir();
                    });
                  },
                  child: const Text(T.reintentar),
                ),
              ],
            ),
          ),
        );
      }
      _dato = snap.data as R;
      _hayDato = true;
      return _dibujar(context, snap.data as R);
    },
  );
}

/// Aviso fijo al pie de las pestañas de solo lectura.
class PieAviso extends StatelessWidget {
  const PieAviso(this.texto, {super.key});

  final String texto;

  @override
  Widget build(BuildContext context) => Container(
    width: double.infinity,
    padding: const EdgeInsets.fromLTRB(14, 8, 14, 10),
    decoration: BoxDecoration(
      border: Border(top: BorderSide(color: C.line)),
    ),
    child: Text(texto, style: Theme.of(context).textTheme.bodySmall),
  );
}

/// Etiqueta chica «solo lectura».
class Etiqueta extends StatelessWidget {
  const Etiqueta(this.texto, {super.key});

  final String texto;

  @override
  Widget build(BuildContext context) => Container(
    padding: const EdgeInsets.symmetric(horizontal: 7, vertical: 2),
    decoration: BoxDecoration(
      border: Border.all(color: C.line),
      borderRadius: BorderRadius.circular(5),
    ),
    child: Text(texto, style: TextStyle(color: C.mute, fontSize: 10)),
  );
}

/// Texto legible de un error para mostrar en pantalla: el mensaje del servidor si lo hay y, si no, la excepción sin el
/// prefijo «Exception: » ni el nombre de la clase, que a quien usa la app no le dicen nada.
String textoDeError(Object e) {
  if (e is ApiError) return e.message.isEmpty ? T.noSePudo : e.message;
  final t = e.toString().replaceFirst(RegExp(r'^(\w*Exception|\w*Error|Bad state):\s*'), '').trim();
  return t.isEmpty ? T.noSePudo : t;
}

/// Pide confirmar una acción que corta o borra algo. El botón lleva el nombre de la acción (no «Aceptar») y, si es
/// destructiva, va en rojo; «Cancelar» queda neutro para que no se confundan a golpe de vista.
Future<bool> confirmarAccion(
  BuildContext context, {
  required String titulo,
  String? detalle,
  required String accion,
  bool destructiva = true,
}) async {
  final r = await showDialog<bool>(
    context: context,
    builder: (d) => AlertDialog(
      title: Text(titulo),
      content: detalle == null ? null : Text(detalle),
      actions: [
        TextButton(
          onPressed: () => Navigator.of(d).pop(false),
          style: TextButton.styleFrom(foregroundColor: C.mute),
          child: const Text(T.cancelar),
        ),
        FilledButton(
          key: const Key('confirmar-accion'),
          onPressed: () => Navigator.of(d).pop(true),
          style: destructiva
              ? FilledButton.styleFrom(backgroundColor: C.bad, foregroundColor: Colors.white)
              : null,
          child: Text(accion),
        ),
      ],
    ),
  );
  return r == true;
}

/// Pantalla de «no se pudo cargar»: el motivo y «Reintentar». Se usa donde un estado vacío («todo tranquilo») sería
/// mentira porque en realidad no se pudo hablar con la PC.
class VistaError extends StatelessWidget {
  const VistaError({super.key, required this.mensaje, required this.alReintentar});

  final String mensaje;
  final VoidCallback alReintentar;

  @override
  Widget build(BuildContext context) => Center(
    child: Padding(
      padding: const EdgeInsets.symmetric(horizontal: 32),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          Icon(Icons.cloud_off_outlined, size: 40, color: C.bad),
          const SizedBox(height: 12),
          Text(T.sinConexionPc, style: Theme.of(context).textTheme.titleMedium),
          const SizedBox(height: 6),
          Text(mensaje, textAlign: TextAlign.center, style: Theme.of(context).textTheme.bodySmall),
          const SizedBox(height: 14),
          OutlinedButton(
            key: const Key('reintentar'),
            onPressed: alReintentar,
            style: OutlinedButton.styleFrom(minimumSize: const Size(48, 48)),
            child: const Text(T.reintentar),
          ),
        ],
      ),
    ),
  );
}
