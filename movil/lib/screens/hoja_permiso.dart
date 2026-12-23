import 'dart:convert';

import 'package:flutter/material.dart';

import '../controlador.dart';
import '../modelos.dart';
import '../textos.dart';
import '../theme.dart';
import 'hoja_con_teclado.dart';

/// Hoja de un pedido de Claude: el detalle completo de un permiso (con ✗ y ✓), o las preguntas con opciones. Se abre al
/// tocar la fila en Atención o el aviso dentro del chat de esa sesión.
Future<void> mostrarHojaPermiso(
  BuildContext context,
  Controlador c,
  Permiso p,
) => showModalBottomSheet<void>(
  context: context,
  backgroundColor: C.surface,
  isScrollControlled: true,
  builder: (hoja) => hojaConTeclado(
    hoja,
    p.esPregunta
        ? _Pregunta(controlador: c, permiso: p)
        : _Detalle(controlador: c, permiso: p),
  ),
);

/// La entrada completa de la herramienta, legible: el comando tal cual si es una terminal, o el JSON con sangría.
String detalleDeEntrada(Permiso p) {
  final cmd = p.entrada['command'];
  if (cmd is String && cmd.isNotEmpty) return cmd;
  final texto = p.entrada['plan'];
  if (texto is String && texto.isNotEmpty) return texto;
  return const JsonEncoder.withIndent('  ').convert(p.entrada);
}

class _Detalle extends StatefulWidget {
  const _Detalle({required this.controlador, required this.permiso});

  final Controlador controlador;
  final Permiso permiso;

  @override
  State<_Detalle> createState() => _DetalleState();
}

class _DetalleState extends State<_Detalle> {
  bool _ocupada = false;

  Future<void> _decidir(bool permitir) async {
    final nav = Navigator.of(context);
    final mensajes = ScaffoldMessenger.of(context);
    setState(() => _ocupada = true);
    try {
      await widget.controlador.decidir(widget.permiso, permitir);
      nav.pop();
    } on SinConfirmar {
      if (mounted) setState(() => _ocupada = false);
    } catch (_) {
      mensajes.showSnackBar(const SnackBar(content: Text(T.noSePudoDecidir)));
      if (mounted) setState(() => _ocupada = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    final p = widget.permiso;
    final sesion =
        widget.controlador.nombreDeSesion(p.sesion) ?? T.sesionSinNombre;
    return SafeArea(
      child: Padding(
        padding: const EdgeInsets.fromLTRB(16, 16, 16, 12),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text('$sesion ${T.pidePermisoTitulo}', style: tt.titleMedium),
            const SizedBox(height: 2),
            Text(
              p.herramienta,
              style: TextStyle(color: C.accent, fontSize: 12),
            ),
            const SizedBox(height: 10),
            Flexible(
              child: Container(
                width: double.infinity,
                padding: const EdgeInsets.all(10),
                decoration: BoxDecoration(
                  color: C.raised,
                  borderRadius: BorderRadius.circular(8),
                ),
                child: SingleChildScrollView(
                  child: SelectableText(detalleDeEntrada(p), style: mono),
                ),
              ),
            ),
            const SizedBox(height: 14),
            Row(
              children: [
                Expanded(
                  child: OutlinedButton(
                    onPressed: _ocupada ? null : () => _decidir(false),
                    child: const Text(T.rechazar),
                  ),
                ),
                const SizedBox(width: 10),
                Expanded(
                  child: FilledButton(
                    onPressed: _ocupada ? null : () => _decidir(true),
                    child: const Text(T.aprobar),
                  ),
                ),
              ],
            ),
          ],
        ),
      ),
    );
  }
}

class _Pregunta extends StatefulWidget {
  const _Pregunta({required this.controlador, required this.permiso});

  final Controlador controlador;
  final Permiso permiso;

  @override
  State<_Pregunta> createState() => _PreguntaState();
}

class _PreguntaState extends State<_Pregunta> {
  /// Por pregunta: etiquetas elegidas. «Otra respuesta» se guarda aparte, como texto libre.
  late final List<Set<String>> _elegidas = [
    for (final _ in widget.permiso.preguntas) <String>{},
  ];
  late final List<TextEditingController> _libres = [
    for (final _ in widget.permiso.preguntas) TextEditingController(),
  ];
  late final List<bool> _usaLibre = [
    for (final _ in widget.permiso.preguntas) false,
  ];
  bool _ocupada = false;

  @override
  void dispose() {
    for (final c in _libres) {
      c.dispose();
    }
    super.dispose();
  }

  /// La respuesta de la pregunta `i` tal como la espera el servidor: la etiqueta elegida, o varias separadas por coma.
  String? _respuesta(int i) {
    if (_usaLibre[i]) {
      final t = _libres[i].text.trim();
      return t.isEmpty ? null : t;
    }
    return _elegidas[i].isEmpty ? null : _elegidas[i].join(', ');
  }

  bool get _completa {
    for (var i = 0; i < _elegidas.length; i++) {
      if (_respuesta(i) == null) return false;
    }
    return _elegidas.isNotEmpty;
  }

  Future<void> _enviar() async {
    final nav = Navigator.of(context);
    final mensajes = ScaffoldMessenger.of(context);
    final qs = widget.permiso.preguntas;
    final respuestas = {
      for (var i = 0; i < qs.length; i++) qs[i].pregunta: _respuesta(i)!,
    };
    setState(() => _ocupada = true);
    try {
      await widget.controlador.responder(widget.permiso, respuestas);
      nav.pop();
    } on SinConfirmar {
      if (mounted) setState(() => _ocupada = false);
    } catch (_) {
      mensajes.showSnackBar(const SnackBar(content: Text(T.noSePudoDecidir)));
      if (mounted) setState(() => _ocupada = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    final qs = widget.permiso.preguntas;
    return SafeArea(
      child: Padding(
        padding: const EdgeInsets.fromLTRB(16, 16, 16, 12),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(
              widget.controlador.nombreDeSesion(widget.permiso.sesion) ??
                  T.sesionSinNombre,
              style: tt.bodySmall,
            ),
            const SizedBox(height: 2),
            Text(T.teHacePregunta, style: tt.titleMedium),
            const SizedBox(height: 8),
            Flexible(
              child: SingleChildScrollView(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    for (var i = 0; i < qs.length; i++) ...[
                      if (i > 0) const SizedBox(height: 14),
                      Text(
                        qs[i].pregunta,
                        style: tt.titleMedium?.copyWith(
                          fontWeight: FontWeight.w500,
                        ),
                      ),
                      const SizedBox(height: 6),
                      for (final o in qs[i].opciones)
                        _Opcion(
                          etiqueta: o.etiqueta,
                          detalle: o.detalle,
                          marcada:
                              !_usaLibre[i] &&
                              _elegidas[i].contains(o.etiqueta),
                          multiple: qs[i].multiple,
                          alTocar: () => setState(() {
                            _usaLibre[i] = false;
                            if (qs[i].multiple) {
                              _elegidas[i].contains(o.etiqueta)
                                  ? _elegidas[i].remove(o.etiqueta)
                                  : _elegidas[i].add(o.etiqueta);
                            } else {
                              _elegidas[i]
                                ..clear()
                                ..add(o.etiqueta);
                            }
                          }),
                        ),
                      _Opcion(
                        etiqueta: T.otraRespuesta,
                        detalle: '',
                        marcada: _usaLibre[i],
                        multiple: false,
                        alTocar: () => setState(() => _usaLibre[i] = true),
                      ),
                      if (_usaLibre[i])
                        Padding(
                          padding: const EdgeInsets.only(top: 6),
                          child: TextField(
                            controller: _libres[i],
                            minLines: 1,
                            maxLines: 4,
                            onChanged: (_) => setState(() {}),
                            decoration: const InputDecoration(
                              hintText: T.escribiRespuesta,
                              isDense: true,
                            ),
                          ),
                        ),
                    ],
                  ],
                ),
              ),
            ),
            const SizedBox(height: 14),
            Row(
              children: [
                Expanded(
                  child: OutlinedButton(
                    onPressed: () => Navigator.of(context).pop(),
                    child: const Text(T.despues),
                  ),
                ),
                const SizedBox(width: 10),
                Expanded(
                  child: FilledButton(
                    onPressed: _ocupada || !_completa ? null : _enviar,
                    child: const Text(T.responder),
                  ),
                ),
              ],
            ),
          ],
        ),
      ),
    );
  }
}

class _Opcion extends StatelessWidget {
  const _Opcion({
    required this.etiqueta,
    required this.detalle,
    required this.marcada,
    required this.multiple,
    required this.alTocar,
  });

  final String etiqueta;
  final String detalle;
  final bool marcada;
  final bool multiple;
  final VoidCallback alTocar;

  @override
  Widget build(BuildContext context) => Container(
    margin: const EdgeInsets.only(bottom: 6),
    decoration: BoxDecoration(
      color: marcada ? C.accent.withValues(alpha: 0.12) : C.raised,
      border: Border.all(color: marcada ? C.accent : C.line),
      borderRadius: BorderRadius.circular(8),
    ),
    child: InkWell(
      borderRadius: BorderRadius.circular(8),
      onTap: alTocar,
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 10),
        child: Row(
          children: [
            Icon(
              multiple
                  ? (marcada ? Icons.check_box : Icons.check_box_outline_blank)
                  : (marcada
                        ? Icons.radio_button_checked
                        : Icons.radio_button_off),
              size: 18,
              color: marcada ? C.accent : C.mute,
            ),
            const SizedBox(width: 10),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(etiqueta),
                  if (detalle.isNotEmpty)
                    Text(detalle, style: Theme.of(context).textTheme.bodySmall),
                ],
              ),
            ),
          ],
        ),
      ),
    ),
  );
}
