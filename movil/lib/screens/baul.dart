import 'package:flutter/material.dart';

import '../api.dart';
import '../modelos.dart';
import '../textos.dart';
import '../theme.dart';
import '../tiempo.dart';

/// Un ítem de la lista del baúl. El servidor nunca devuelve el texto: solo el título y datos para reconocerlo.
class ItemBaul {
  ItemBaul({
    required this.id,
    required this.titulo,
    required this.secreto,
    required this.cuenta,
    required this.creado,
  });

  factory ItemBaul.desde(Map<String, dynamic> j) => ItemBaul(
    id: j['id'] as String? ?? '',
    titulo: j['titulo'] as String? ?? '',
    secreto: j['secreto'] as bool? ?? false,
    cuenta: j['cuenta'] as String? ?? '',
    creado: DateTime.tryParse(j['creado'] as String? ?? ''),
  );

  final String id;
  final String titulo;
  final bool secreto;
  final String cuenta;
  final DateTime? creado;
}

/// El baúl: un buzón de una sola vía para pasarle datos a Claude cuando no estás en la PC. Lo guardado queda en una
/// carpeta de la PC fuera de git y desde acá solo se ve la lista de títulos: el texto no vuelve al teléfono.
class PantallaBaul extends StatefulWidget {
  const PantallaBaul({super.key, required this.api, this.cuentas = const []});

  final Api api;
  final List<Cuenta> cuentas;

  @override
  State<PantallaBaul> createState() => _PantallaBaulState();
}

class _PantallaBaulState extends State<PantallaBaul> {
  final _titulo = TextEditingController();
  final _texto = TextEditingController();
  bool _secreto = false;
  String _cuenta = '';
  bool _guardando = false;
  String? _aviso;
  List<ItemBaul>? _items;
  String? _errorLista;

  @override
  void initState() {
    super.initState();
    _cargar();
  }

  @override
  void dispose() {
    _titulo.dispose();
    _texto.dispose();
    super.dispose();
  }

  Future<void> _cargar() async {
    try {
      final j = await widget.api.obtener('/api/baul') as Map<String, dynamic>;
      if (!mounted) return;
      setState(() {
        _items = [
          for (final x in (j['items'] as List? ?? const []))
            ItemBaul.desde(x as Map<String, dynamic>),
        ];
        _errorLista = null;
      });
    } catch (_) {
      if (mounted) setState(() => _errorLista = T.baulNoCargo);
    }
  }

  Future<void> _guardar() async {
    if (_texto.text.trim().isEmpty || _guardando) return;
    setState(() {
      _guardando = true;
      _aviso = null;
    });
    try {
      await widget.api.enviar('POST', '/api/baul', {
        'titulo': _titulo.text.trim(),
        'texto': _texto.text,
        'secreto': _secreto,
        if (_cuenta.isNotEmpty) 'cuenta': _cuenta,
      });
      _titulo.clear();
      _texto.clear();
      if (!mounted) return;
      setState(() {
        _guardando = false;
        _secreto = false;
        _aviso = T.baulGuardado;
      });
      await _cargar();
    } on ApiError catch (e) {
      if (mounted) {
        setState(() {
          _guardando = false;
          _aviso = e.message;
        });
      }
    } catch (_) {
      if (mounted) {
        setState(() {
          _guardando = false;
          _aviso = T.baulNoSeGuardo;
        });
      }
    }
  }

  Future<void> _borrar(ItemBaul it) async {
    try {
      await widget.api.enviar('DELETE', '/api/baul/${it.id}');
    } catch (_) {
      // si ya no estaba, igual se refresca la lista
    }
    await _cargar();
  }

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    return Scaffold(
      body: SafeArea(
        child: ListView(
          padding: const EdgeInsets.fromLTRB(16, 6, 16, 24),
          children: [
            Row(
              children: [
                IconButton(
                  tooltip: T.volver,
                  onPressed: () => Navigator.of(context).maybePop(),
                  icon: const Icon(Icons.arrow_back),
                ),
                Text(T.baul, style: tt.titleLarge),
              ],
            ),
            Text(T.baulExplicacion, style: tt.bodySmall),
            const SizedBox(height: 12),
            TextField(
              key: const Key('baul-titulo'),
              controller: _titulo,
              decoration: const InputDecoration(labelText: T.baulTitulo),
            ),
            const SizedBox(height: 8),
            TextField(
              key: const Key('baul-texto'),
              controller: _texto,
              // Flutter no admite un campo oculto de varias líneas: un secreto es una clave, que cabe en una.
              minLines: _secreto ? 1 : 4,
              maxLines: _secreto ? 1 : 10,
              onChanged: (_) => setState(() {}),
              obscureText: _secreto,
              enableSuggestions: !_secreto,
              autocorrect: !_secreto,
              decoration: const InputDecoration(labelText: T.baulTexto),
            ),
            SwitchListTile(
              key: const Key('baul-secreto'),
              contentPadding: EdgeInsets.zero,
              title: const Text(T.baulSecreto),
              subtitle: Text(T.baulSecretoDetalle, style: tt.bodySmall),
              value: _secreto,
              onChanged: (v) => setState(() => _secreto = v),
            ),
            if (widget.cuentas.isNotEmpty) ...[
              Wrap(
                spacing: 6,
                children: [
                  ChoiceChip(
                    label: const Text(T.baulSinCuenta),
                    selected: _cuenta.isEmpty,
                    onSelected: (_) => setState(() => _cuenta = ''),
                  ),
                  for (final c in widget.cuentas)
                    ChoiceChip(
                      label: Text(c.etiqueta),
                      selected: _cuenta == c.nombre,
                      onSelected: (_) => setState(() => _cuenta = c.nombre),
                    ),
                ],
              ),
              const SizedBox(height: 8),
            ],
            FilledButton(
              key: const Key('baul-guardar'),
              onPressed: _texto.text.trim().isEmpty || _guardando
                  ? null
                  : _guardar,
              child: Text(_guardando ? T.baulGuardando : T.guardar),
            ),
            if (_aviso != null) ...[
              const SizedBox(height: 6),
              Text(_aviso!, style: tt.bodySmall),
            ],
            const SizedBox(height: 18),
            Text(
              T.baulGuardados.toUpperCase(),
              style: TextStyle(
                color: C.mute,
                fontSize: 11,
                letterSpacing: 0.6,
              ),
            ),
            if (_errorLista != null)
              Padding(
                padding: const EdgeInsets.only(top: 8),
                child: Text(_errorLista!, style: tt.bodySmall),
              )
            else if (_items == null)
              const Padding(
                padding: EdgeInsets.only(top: 12),
                child: LinearProgressIndicator(minHeight: 2),
              )
            else if (_items!.isEmpty)
              Padding(
                padding: const EdgeInsets.only(top: 8),
                child: Text(T.baulVacio, style: tt.bodySmall),
              )
            else
              for (final it in _items!)
                ListTile(
                  key: Key('baul-item-${it.id}'),
                  contentPadding: EdgeInsets.zero,
                  leading: Icon(
                    it.secreto ? Icons.lock_outline : Icons.notes,
                    size: 20,
                    color: it.secreto ? C.warn : C.mute,
                  ),
                  title: Text(it.titulo),
                  subtitle: Text(
                    [
                      if (it.cuenta.isNotEmpty) it.cuenta,
                      if (it.creado != null)
                        hace(it.creado!.millisecondsSinceEpoch ~/ 1000),
                    ].join(' · '),
                    style: tt.bodySmall,
                  ),
                  trailing: IconButton(
                    tooltip: T.baulBorrar,
                    icon: const Icon(Icons.delete_outline, size: 20),
                    onPressed: () => _borrar(it),
                  ),
                ),
          ],
        ),
      ),
    );
  }
}
