import 'package:flutter/material.dart';

import '../api.dart';
import '../dictado.dart';
import '../textos.dart';
import '../theme.dart';
import '../groq.dart';
import 'estado_dictado.dart';
import 'hoja_con_teclado.dart';

/// Hoja de dictado: graba apenas se abre, manda el audio a la PC y muestra el texto para corregirlo. Solo «Enviar» lo
/// manda a la sesión; `alEnviar` devuelve false si no hubo conexión, y entonces el texto se conserva.
Future<void> mostrarHojaDictado(
  BuildContext context,
  Api api,
  Grabadora grabadora,
  bool Function(String) alEnviar, {
  Groq? groq,
  String textoInicial = '',
}) => showModalBottomSheet<void>(
  context: context,
  backgroundColor: C.surface,
  isScrollControlled: true,
  isDismissible: false,
  builder: (hoja) => hojaConTeclado(
    hoja,
    HojaDictado(
      api: api,
      grabadora: grabadora,
      alEnviar: alEnviar,
      groq: groq,
      textoInicial: textoInicial,
    ),
  ),
);

class HojaDictado extends StatefulWidget {
  const HojaDictado({
    super.key,
    required this.api,
    required this.grabadora,
    required this.alEnviar,
    this.groq,
    this.textoInicial = '',
  });

  final Api api;
  final Grabadora grabadora;
  final bool Function(String) alEnviar;
  final Groq? groq;

  /// Lo que ya estaba escrito en la caja del chat: lo dictado se suma después de eso y todo sale en un solo mensaje.
  /// Si se cancela, la caja del chat queda como estaba.
  final String textoInicial;

  @override
  State<HojaDictado> createState() => _HojaDictadoState();
}

class _HojaDictadoState extends State<HojaDictado> {
  late final Dictado _d = Dictado(
    widget.api,
    widget.grabadora,
    groq: widget.groq,
  )..iniciar();
  final _texto = TextEditingController();
  EtapaDictado _vista = EtapaDictado.listo;

  @override
  void initState() {
    super.initState();
    _d.addListener(_cambio);
  }

  /// Cuando llega el texto transcripto se copia a la caja editable, una sola vez y después de lo que ya había escrito.
  void _cambio() {
    if (_d.etapa == EtapaDictado.revisando &&
        _vista != EtapaDictado.revisando) {
      final previo = widget.textoInicial.trimRight();
      _texto.text = previo.isEmpty ? _d.texto : '$previo ${_d.texto}';
    }
    _vista = _d.etapa;
  }

  @override
  void dispose() {
    _d.removeListener(_cambio);
    _d.dispose();
    _texto.dispose();
    super.dispose();
  }

  void _enviar() {
    if (_texto.text.trim().isEmpty) return;
    if (widget.alEnviar(_texto.text)) {
      Navigator.of(context).pop();
    } else {
      ScaffoldMessenger.of(context)
          .showSnackBar(const SnackBar(content: Text(T.noSeEnvio)));
    }
  }

  @override
  Widget build(BuildContext context) => SafeArea(
    child: Padding(
      padding: const EdgeInsets.fromLTRB(16, 16, 16, 12),
      child: ListenableBuilder(
        listenable: _d,
        builder: (context, _) {
          final tt = Theme.of(context).textTheme;
          switch (_d.etapa) {
            case EtapaDictado.listo:
            case EtapaDictado.grabando:
              final grabando = _d.etapa == EtapaDictado.grabando;
              return _Fijo(
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    // El micrófono grande también es el botón: es lo primero que se busca con el pulgar.
                    GestureDetector(
                      onTap: grabando ? _d.detener : _d.iniciar,
                      child: Container(
                        width: 84,
                        height: 84,
                        decoration: BoxDecoration(
                          shape: BoxShape.circle,
                          color: (grabando ? C.bad : C.accent).withValues(
                            alpha: 0.14,
                          ),
                          border: Border.all(
                            color: grabando ? C.bad : C.accent,
                            width: 2,
                          ),
                        ),
                        child: Icon(
                          grabando ? Icons.stop_rounded : Icons.mic,
                          size: 40,
                          color: grabando ? C.bad : C.accent,
                        ),
                      ),
                    ),
                    const SizedBox(height: 12),
                    if (grabando)
                      Row(
                        mainAxisSize: MainAxisSize.min,
                        children: [
                          PuntoGrabando(segundos: _d.segundos),
                          const SizedBox(width: 8),
                          Text(
                            '${T.grabando} ${reloj(_d.segundos)}',
                            style: tt.titleMedium?.copyWith(
                              fontFeatures: const [
                                FontFeature.tabularFigures(),
                              ],
                            ),
                          ),
                        ],
                      )
                    else
                      Text(T.toqueParaHablar, style: tt.titleMedium),
                    const SizedBox(height: 16),
                    Row(
                      children: [
                        Expanded(
                          child: OutlinedButton(
                            onPressed: () => Navigator.of(context).pop(),
                            child: const Text(T.cancelar),
                          ),
                        ),
                        const SizedBox(width: 10),
                        Expanded(
                          child: FilledButton(
                            style: grabando
                                ? FilledButton.styleFrom(
                                    backgroundColor: C.bad,
                                    foregroundColor: C.bg,
                                  )
                                : null,
                            onPressed: grabando ? _d.detener : _d.iniciar,
                            child: Text(grabando ? T.parar : T.grabar),
                          ),
                        ),
                      ],
                    ),
                  ],
                ),
              );
            case EtapaDictado.transcribiendo:
              return _Fijo(
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    const SizedBox(
                      width: 84,
                      height: 84,
                      child: Center(
                        child: SizedBox(
                          width: 40,
                          height: 40,
                          child: CircularProgressIndicator(strokeWidth: 3),
                        ),
                      ),
                    ),
                    const SizedBox(height: 12),
                    Text(T.transcribiendo, style: tt.titleMedium),
                    const SizedBox(height: 16),
                    // Mismo alto que los botones de arriba, para que la hoja no se encoja ni salte.
                    const SizedBox(height: 40),
                  ],
                ),
              );
            case EtapaDictado.revisando:
              return Column(
                mainAxisSize: MainAxisSize.min,
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Row(
                    children: [
                      Expanded(
                        child: Text(T.textoDictado, style: tt.bodySmall),
                      ),
                      Container(
                        padding: const EdgeInsets.symmetric(
                          horizontal: 8,
                          vertical: 2,
                        ),
                        decoration: BoxDecoration(
                          color: C.raised,
                          borderRadius: BorderRadius.circular(8),
                        ),
                        child: Text(
                          T.transcriptoPor(_d.motor),
                          style: tt.labelSmall,
                        ),
                      ),
                    ],
                  ),
                  const SizedBox(height: 8),
                  TextField(
                    controller: _texto,
                    minLines: 2,
                    maxLines: 8,
                    autofocus: false,
                    onChanged: (_) => setState(() {}),
                    decoration: InputDecoration(
                      filled: true,
                      fillColor: C.raised,
                      border: OutlineInputBorder(
                        borderRadius: BorderRadius.circular(10),
                        borderSide: BorderSide.none,
                      ),
                    ),
                  ),
                  const SizedBox(height: 14),
                  Row(
                    children: [
                      Expanded(
                        child: OutlinedButton(
                          onPressed: () => Navigator.of(context).pop(),
                          child: const Text(T.descartar),
                        ),
                      ),
                      const SizedBox(width: 8),
                      Expanded(
                        child: OutlinedButton(
                          onPressed: _d.repetir,
                          child: const Text(T.repetir),
                        ),
                      ),
                      const SizedBox(width: 8),
                      Expanded(
                        child: FilledButton(
                          onPressed: _texto.text.trim().isEmpty
                              ? null
                              : _enviar,
                          child: const Text(T.enviar),
                        ),
                      ),
                    ],
                  ),
                ],
              );
            case EtapaDictado.error:
              return Column(
                mainAxisSize: MainAxisSize.min,
                children: [
                  Icon(Icons.mic_off, size: 32, color: C.bad),
                  const SizedBox(height: 8),
                  Text(
                    _d.error ?? '',
                    textAlign: TextAlign.center,
                    style: tt.bodySmall,
                  ),
                  const SizedBox(height: 14),
                  Row(
                    children: [
                      Expanded(
                        child: OutlinedButton(
                          onPressed: () => Navigator.of(context).pop(),
                          child: const Text(T.cancelar),
                        ),
                      ),
                      const SizedBox(width: 10),
                      Expanded(
                        child: FilledButton(
                          onPressed: _d.repetir,
                          child: const Text(T.reintentar),
                        ),
                      ),
                    ],
                  ),
                ],
              );
          }
        },
      ),
    ),
  );
}

/// Alto mínimo común a las etapas de grabar y pasar a texto: la hoja no se agranda ni se achica entre una y otra.
class _Fijo extends StatelessWidget {
  const _Fijo({required this.child});

  final Widget child;

  @override
  Widget build(BuildContext context) => ConstrainedBox(
    constraints: const BoxConstraints(minHeight: 200),
    child: Center(child: child),
  );
}
