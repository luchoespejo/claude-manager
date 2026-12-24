import 'dart:async';
import 'dart:io';

import 'package:flutter/material.dart';

import '../api.dart';
import '../idioma.dart';
import '../registro.dart';
import '../textos.dart';
import '../theme.dart';
import 'escaner.dart';

/// Primera pantalla: vincula el teléfono con la PC. Acepta la dirección sola más la clave, o el enlace
/// completo que muestra la PC (la clave viaja dentro de él). El QR se agrega en una etapa posterior.
class Conexion extends StatefulWidget {
  const Conexion({
    super.key,
    required this.api,
    required this.alVincular,
    this.escanear,
  });

  final Api api;
  final VoidCallback alVincular;

  /// Abre la cámara y devuelve el enlace del QR. Las pruebas ponen uno que no usa cámara.
  final Future<String?> Function(BuildContext)? escanear;

  @override
  State<Conexion> createState() => _ConexionState();
}

class _ConexionState extends State<Conexion> {
  final _direccion = TextEditingController();
  bool _enCurso = false;
  String? _error;

  @override
  void dispose() {
    _direccion.dispose();
    super.dispose();
  }

  /// El QR trae el enlace completo con la clave: alcanza para vincular sin escribir nada.
  /// Tipo y mensaje del error, acortados: sin el mensaje no se puede saber de qué plugin viene (un `PlatformException`
  /// pelado no dice nada). Nunca incluye el enlace ni la clave.
  String _motivo(Object e) {
    var t = Registro.limpiar('${e.runtimeType}: $e');
    Registro.instancia.anotar(tr('Vincular falló: $t', 'Linking failed: $t'));
    if (t.length > 200) t = '${t.substring(0, 200)}…';
    return t;
  }

  Future<void> _escanear() async {
    final f =
        widget.escanear ??
        (c) => Navigator.of(c)
            .push<String>(MaterialPageRoute(builder: (_) => const Escaner()));
    final enlace = await f(context);
    if (enlace == null || !mounted) return;
    _direccion.text = enlace;
    await _conectar();
  }

  Future<void> _conectar() async {
    final dir = _direccion.text.trim();
    if (dir.isEmpty) return setState(() => _error = T.faltaDireccion);
    // El enlace de la PC lleva la dirección y la clave juntas: sin clave adentro no hay nada que mandar.
    if (Api.leerDireccion(dir).clave == null) {
      return setState(() => _error = T.faltaClave);
    }
    setState(() {
      _enCurso = true;
      _error = null;
    });
    try {
      await widget.api.vincular(dir, '');
      if (!mounted) return;
      // Vinculó, pero el teléfono no pudo guardarlo: funciona ahora y hay que volver a vincular al reabrir. Se avisa.
      final aviso = widget.api.errorAlGuardar;
      if (aviso != null) {
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(
            content: Text(T.noSeGuardoVinculo(aviso)),
            // Largo y sin vencer pronto: hay que poder leerlo y sacarle una captura.
            duration: const Duration(minutes: 2),
            showCloseIcon: true,
          ),
        );
      }
      widget.alVincular();
    } on ApiError catch (e) {
      if (mounted) setState(() => _error = e.message);
    } on SocketException {
      if (mounted) setState(() => _error = T.sinConexion);
    } on HandshakeException {
      if (mounted) setState(() => _error = T.sinConexion);
    } on TimeoutException {
      if (mounted) setState(() => _error = T.pcNoContesta);
    } catch (e) {
      // Cualquier otro corte (conexión cerrada a medias, certificado, enlace mal formado): se muestra, nunca se calla.
      if (mounted) {
        setState(() => _error = T.noSePudoVincular(_motivo(e)));
      }
    } finally {
      if (mounted) setState(() => _enCurso = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    return ListView(
      padding: const EdgeInsets.fromLTRB(16, 28, 16, 24),
      children: [
        Text(T.conectarTitulo, style: tt.titleLarge),
        const SizedBox(height: 8),
        Text(T.conectarExplicacion, style: tt.bodySmall),
        const SizedBox(height: 20),
        SizedBox(
          height: 44,
          child: FilledButton.icon(
            onPressed: _enCurso ? null : _escanear,
            icon: const Icon(Icons.qr_code_scanner, size: 18),
            label: Text(T.escanearQr),
          ),
        ),
        const SizedBox(height: 14),
        Center(child: Text(T.oEscribi, style: tt.bodySmall)),
        const SizedBox(height: 14),
        _Campo(
          etiqueta: T.enlace,
          controlador: _direccion,
          ayuda: T.enlaceAyuda,
          teclado: TextInputType.url,
        ),
        if (_error != null) ...[
          const SizedBox(height: 12),
          Text(
            _error!,
            key: const Key('error'),
            style: TextStyle(color: C.bad, fontSize: 12),
          ),
        ],
        const SizedBox(height: 18),
        SizedBox(
          height: 44,
          child: FilledButton(
            onPressed: _enCurso ? null : _conectar,
            child: Text(_enCurso ? T.conectando : T.conectar),
          ),
        ),
        const SizedBox(height: 14),
        Text(T.dondeClave, style: tt.bodySmall),
      ],
    );
  }
}

class _Campo extends StatelessWidget {
  const _Campo({
    required this.etiqueta,
    required this.controlador,
    this.ayuda,
    this.teclado,
  }) : oculto = false;

  final String etiqueta;
  final TextEditingController controlador;
  final String? ayuda;
  final TextInputType? teclado;
  final bool oculto;

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      Text(etiqueta, style: Theme.of(context).textTheme.bodySmall),
      const SizedBox(height: 6),
      TextField(
        controller: controlador,
        obscureText: oculto,
        keyboardType: teclado,
        autocorrect: false,
        enableSuggestions: false,
        decoration: InputDecoration(
          hintText: ayuda,
          filled: true,
          fillColor: C.raised,
          contentPadding: const EdgeInsets.symmetric(
            horizontal: 12,
            vertical: 14,
          ),
          border: OutlineInputBorder(
            borderRadius: BorderRadius.circular(10),
            borderSide: BorderSide(color: C.line),
          ),
          enabledBorder: OutlineInputBorder(
            borderRadius: BorderRadius.circular(10),
            borderSide: BorderSide(color: C.line),
          ),
        ),
      ),
    ],
  );
}
