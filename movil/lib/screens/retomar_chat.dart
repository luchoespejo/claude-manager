import 'package:flutter/material.dart';

import '../api.dart';
import '../modelos.dart';
import '../textos.dart';
import '../theme.dart';
import '../tiempo.dart';

/// Hoja para retomar una conversación de cualquier cuenta y carpeta, sin tener antes otra sesión abierta. Devuelve la elegida
/// o null. Cada conversación solo se retoma con la cuenta que la creó (su archivo vive en la carpeta de esa cuenta): por eso
/// cada fila lleva la suya y el filtro de arriba solo recorta la lista. Con [carpeta] solo lista las de esa carpeta.
Future<ChatRetomable?> elegirChatARetomar(
  BuildContext context,
  Api api,
  List<Cuenta> cuentas, {
  String? cuenta,
  String? carpeta,
}) => showModalBottomSheet<ChatRetomable>(
  context: context,
  backgroundColor: C.surface,
  isScrollControlled: true,
  builder: (_) => _HojaRetomar(
    api: api,
    cuentas: cuentas,
    cuenta: cuenta,
    carpeta: carpeta,
  ),
);

class _HojaRetomar extends StatefulWidget {
  const _HojaRetomar({
    required this.api,
    required this.cuentas,
    required this.cuenta,
    required this.carpeta,
  });

  final Api api;
  final List<Cuenta> cuentas;
  final String? cuenta;
  final String? carpeta;

  @override
  State<_HojaRetomar> createState() => _HojaRetomarState();
}

class _HojaRetomarState extends State<_HojaRetomar> {
  String _filtro = '';
  List<ChatRetomable> _filas = [];
  bool _cargando = false;
  bool _hayMas = true;
  bool _fallo = false;

  @override
  void initState() {
    super.initState();
    _filtro = widget.cuenta ?? '';
    _cargar(desdeCero: true);
  }

  Future<void> _cargar({bool desdeCero = false}) async {
    final filtro = _filtro;
    if (desdeCero) {
      _filas = [];
      _hayMas = true;
    }
    setState(() {
      _cargando = true;
      _fallo = false;
    });
    try {
      final j = await widget.api.obtener(
        '/api/m/chats?profile=${Uri.encodeQueryComponent(filtro)}&offset=${_filas.length}'
        '${widget.carpeta == null ? '' : '&cwd=${Uri.encodeQueryComponent(widget.carpeta!)}'}',
      ) as List;
      // Se cambió de cuenta mientras cargaba: esta respuesta ya no corresponde.
      if (!mounted || filtro != _filtro) return;
      final pagina = [
        for (final c in j) ChatRetomable.desde(c as Map<String, dynamic>),
      ];
      setState(() {
        _filas = [..._filas, ...pagina];
        _hayMas = pagina.isNotEmpty;
        _cargando = false;
      });
    } catch (_) {
      if (mounted && filtro == _filtro) {
        setState(() {
          _cargando = false;
          _fallo = true;
        });
      }
    }
  }

  void _elegirFiltro(String v) {
    if (v == _filtro) return;
    _filtro = v;
    _cargar(desdeCero: true);
  }

  Cuenta? _cuentaDe(String nombre) =>
      widget.cuentas.where((c) => c.nombre == nombre).firstOrNull;

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    return SafeArea(
      child: ConstrainedBox(
        constraints: BoxConstraints(
          maxHeight: MediaQuery.sizeOf(context).height * 0.85,
        ),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Padding(
              padding: const EdgeInsets.fromLTRB(16, 16, 16, 6),
              child: Text(
                widget.carpeta == null
                    ? T.retomarChat
                    : T.retomarChatDe(
                        widget.carpeta!
                                .split('/')
                                .where((p) => p.isNotEmpty)
                                .lastOrNull ??
                            widget.carpeta!,
                      ),
                style: tt.titleMedium,
              ),
            ),
            Padding(
              padding: const EdgeInsets.symmetric(horizontal: 16),
              child: Wrap(
                spacing: 8,
                children: [
                  ChoiceChip(
                    key: const Key('filtro-todas'),
                    label: const Text(T.todasLasCuentas),
                    selected: _filtro.isEmpty,
                    onSelected: (_) => _elegirFiltro(''),
                  ),
                  for (final c in widget.cuentas)
                    ChoiceChip(
                      key: Key('filtro-${c.nombre}'),
                      label: Text(c.etiqueta),
                      selected: _filtro == c.nombre,
                      onSelected: (_) => _elegirFiltro(c.nombre),
                    ),
                ],
              ),
            ),
            Flexible(
              child: ListView(
                shrinkWrap: true,
                children: [
                  for (final c in _filas)
                    ListTile(
                      key: Key('chat-${c.id}'),
                      minVerticalPadding: 10,
                      title: Text(
                        c.titulo.isEmpty ? T.chatSinTexto : c.titulo,
                        maxLines: 2,
                        overflow: TextOverflow.ellipsis,
                      ),
                      subtitle: Text(
                        [
                          c.nombre,
                          hace(c.en),
                          _cuentaDe(c.cuenta)?.etiqueta ?? c.cuenta,
                        ].join(' · '),
                        style: tt.bodySmall,
                      ),
                      onTap: () => Navigator.of(context).pop(c),
                    ),
                  if (_cargando)
                    const Padding(
                      padding: EdgeInsets.all(16),
                      child: Center(child: CircularProgressIndicator()),
                    )
                  else if (_fallo)
                    Padding(
                      padding: const EdgeInsets.all(16),
                      child: Text(T.noSePudoCargarChats, style: tt.bodySmall),
                    )
                  else if (_filas.isEmpty)
                    Padding(
                      padding: const EdgeInsets.all(16),
                      child: Text(
                        _filtro.isEmpty ? T.sinChats : T.sinChatsDeCuenta,
                        style: tt.bodySmall,
                      ),
                    )
                  else if (_hayMas)
                    TextButton(
                      key: const Key('chats-ver-mas'),
                      onPressed: () => _cargar(),
                      child: const Text(T.verMas),
                    ),
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }
}
