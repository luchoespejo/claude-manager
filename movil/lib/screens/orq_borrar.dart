import 'package:flutter/material.dart';

import '../controlador.dart';
import '../modelos_orq.dart';
import '../textos.dart';
import '../theme.dart';

/// Pide confirmar el borrado de un orquestador, mostrando todo lo que se lleva puesto. Hay que escribir su nombre: es lo
/// único de la app que borra ramas y copias de trabajo de la PC, y no se puede deshacer. Devuelve true si se borró.
Future<bool> confirmarBorrarOrq(
  BuildContext context,
  Controlador controlador,
  Orq orq,
) async {
  final r = await showModalBottomSheet<bool>(
    context: context,
    backgroundColor: C.surface,
    isScrollControlled: true,
    builder: (_) => _HojaBorrar(controlador: controlador, orq: orq),
  );
  return r == true;
}

class _HojaBorrar extends StatefulWidget {
  const _HojaBorrar({required this.controlador, required this.orq});

  final Controlador controlador;
  final Orq orq;

  @override
  State<_HojaBorrar> createState() => _HojaBorrarState();
}

class _HojaBorrarState extends State<_HojaBorrar> {
  final _nombre = TextEditingController();
  bool _borrando = false;

  @override
  void dispose() {
    _nombre.dispose();
    super.dispose();
  }

  bool get _coincide => _nombre.text.trim() == widget.orq.nombre.trim();

  Future<void> _borrar() async {
    final nav = Navigator.of(context);
    final msj = ScaffoldMessenger.of(context);
    setState(() => _borrando = true);
    try {
      await widget.controlador.borrarOrq(widget.orq.id);
      msj.showSnackBar(const SnackBar(content: Text(T.orqBorrado)));
      nav.pop(true);
    } catch (e) {
      msj.showSnackBar(SnackBar(content: Text('$e')));
      if (mounted) setState(() => _borrando = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    final o = widget.orq;
    final filas = <(String, String, bool)>[
      (T.orqBorrarMarcha, '${o.enMarcha}', o.enMarcha > 0),
      (T.orqBorrarWorktrees, '${o.worktrees}', o.worktrees > 0),
      (T.orqBorrarRamas, '${o.ramas}', o.ramas > 0),
      (T.orqBorrarRuns, '${o.runsSinAplicar}', o.runsSinAplicar > 0),
      (T.orqBorrarSesion, T.orqBorrarSeCierra, true),
    ];
    return Padding(
      padding: EdgeInsets.only(bottom: MediaQuery.viewInsetsOf(context).bottom),
      child: SafeArea(
        child: SingleChildScrollView(
          padding: const EdgeInsets.fromLTRB(20, 18, 20, 12),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text(T.orqBorrarTitulo(o.nombre), style: tt.titleLarge),
              const SizedBox(height: 8),
              Text(T.orqBorrarAviso, style: tt.bodyMedium),
              const SizedBox(height: 16),
              Container(
                padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 6),
                decoration: BoxDecoration(
                  color: C.raised,
                  borderRadius: BorderRadius.circular(12),
                  border: Border.all(color: C.line),
                ),
                child: Column(
                  children: [
                    for (final (rotulo, valor, pesa) in filas)
                      Padding(
                        padding: const EdgeInsets.symmetric(vertical: 8),
                        child: Row(
                          children: [
                            Expanded(child: Text(rotulo, style: tt.bodyMedium)),
                            Text(
                              valor,
                              style: TextStyle(
                                fontWeight: FontWeight.w700,
                                color: pesa ? C.bad : C.mute,
                              ),
                            ),
                          ],
                        ),
                      ),
                  ],
                ),
              ),
              const SizedBox(height: 16),
              Text(T.orqBorrarEscribi, style: tt.bodySmall),
              const SizedBox(height: 6),
              TextField(
                key: const Key('orq-borrar-nombre'),
                controller: _nombre,
                enabled: !_borrando,
                autocorrect: false,
                decoration: InputDecoration(hintText: o.nombre, isDense: true),
                onChanged: (_) => setState(() {}),
              ),
              const SizedBox(height: 16),
              Row(
                children: [
                  Expanded(
                    child: OutlinedButton(
                      onPressed: _borrando ? null : () => Navigator.of(context).pop(false),
                      child: const Text(T.cancelar),
                    ),
                  ),
                  const SizedBox(width: 10),
                  Expanded(
                    flex: 2,
                    child: FilledButton(
                      key: const Key('orq-borrar-todo'),
                      style: FilledButton.styleFrom(
                        backgroundColor: C.bad,
                        foregroundColor: Colors.white,
                      ),
                      onPressed: _coincide && !_borrando ? _borrar : null,
                      child: const Text(T.orqBorrarTodo),
                    ),
                  ),
                ],
              ),
            ],
          ),
        ),
      ),
    );
  }
}
