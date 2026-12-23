import 'dart:async';

import 'package:flutter/material.dart';

import '../api.dart';
import '../textos.dart';
import '../theme.dart';

/// Lo que Claude pregunta al arrancar, antes de que haya conversación: el diálogo de confianza de la carpeta (carpeta nueva,
/// como la base de un orquestador) u otro que la app no reconoce. Sin esto la sesión queda «esperando» y nada de lo que se
/// escribe llega, sin explicar por qué. Se consulta al servidor mientras la sesión no empezó.
class AvisoArranque extends StatefulWidget {
  const AvisoArranque({
    super.key,
    required this.api,
    required this.sesionId,
    required this.cwd,
  });

  final Api api;
  final String sesionId;
  final String cwd;

  @override
  State<AvisoArranque> createState() => _AvisoArranqueState();
}

class _AvisoArranqueState extends State<AvisoArranque> {
  Timer? _reloj;
  String _prompt = '';
  String _pantalla = '';
  bool _enviando = false;

  @override
  void initState() {
    super.initState();
    // Sin consulta inmediata: una sesión que ya empezó casi siempre tiene mensajes en un instante y no hace falta preguntar.
    _reloj = Timer.periodic(const Duration(seconds: 2), (_) => _consultar());
  }

  @override
  void dispose() {
    _reloj?.cancel();
    super.dispose();
  }

  Future<void> _consultar() async {
    try {
      final l = await widget.api.obtener('/api/m/sessions') as List;
      final s = l
          .cast<Map<String, dynamic>>()
          .where((x) => x['id'] == widget.sesionId)
          .firstOrNull;
      if (!mounted || s == null) return;
      final p = s['prompt'] as String? ?? '';
      final t = s['screen'] as String? ?? '';
      if (p != _prompt || t != _pantalla) {
        setState(() {
          _prompt = p;
          _pantalla = t;
        });
      }
    } catch (_) {
      // sin conexión o servidor viejo: no hay aviso, y el chat ya avisa que reconecta
    }
  }

  Future<void> _contestar(bool acepta) async {
    setState(() => _enviando = true);
    try {
      await widget.api.enviar('POST', '/api/m/trust/${widget.sesionId}', {
        'accept': acepta,
      });
      if (mounted) setState(() => _prompt = '');
    } on ApiError catch (e) {
      if (mounted) {
        ScaffoldMessenger.of(context)
            .showSnackBar(SnackBar(content: Text(e.message)));
      }
    } finally {
      if (mounted) setState(() => _enviando = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    if (_prompt.isEmpty) return const SizedBox.shrink();
    final tt = Theme.of(context).textTheme;
    final confianza = _prompt == 'trust';
    return Container(
      key: const Key('aviso-arranque'),
      width: double.infinity,
      margin: const EdgeInsets.fromLTRB(14, 10, 14, 4),
      padding: const EdgeInsets.all(14),
      decoration: BoxDecoration(
        color: C.warn.withValues(alpha: 0.12),
        borderRadius: BorderRadius.circular(14),
        border: Border.all(color: C.warn.withValues(alpha: 0.5)),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text(
            confianza ? T.confianzaTitulo : T.arranquePideTitulo,
            style: tt.titleSmall,
          ),
          if (confianza) ...[
            const SizedBox(height: 6),
            Text(widget.cwd, style: mono),
            const SizedBox(height: 6),
            Text(T.confianzaDetalle, style: tt.bodySmall),
            const SizedBox(height: 12),
            Row(
              children: [
                Expanded(
                  child: OutlinedButton(
                    key: const Key('confianza-no'),
                    onPressed: _enviando ? null : () => _contestar(false),
                    child: const Text(T.noConfiar),
                  ),
                ),
                const SizedBox(width: 10),
                Expanded(
                  flex: 2,
                  child: FilledButton(
                    key: const Key('confianza-si'),
                    onPressed: _enviando ? null : () => _contestar(true),
                    child: const Text(T.confiar),
                  ),
                ),
              ],
            ),
          ] else ...[
            const SizedBox(height: 6),
            Text(T.arranquePideDetalle, style: tt.bodySmall),
            if (_pantalla.isNotEmpty) ...[
              const SizedBox(height: 8),
              Text(
                _pantalla,
                style: mono,
                maxLines: 14,
                overflow: TextOverflow.ellipsis,
              ),
            ],
          ],
        ],
      ),
    );
  }
}
