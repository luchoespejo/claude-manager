import 'dart:async';

import 'package:flutter/material.dart';

import '../api.dart';
import '../controlador.dart';
import '../modelos.dart';
import '../prs.dart';
import '../textos.dart';
import 'campos.dart';
import 'retomar_chat.dart';
import '../theme.dart';
import '../widgets.dart';

/// Abre una sesión nueva en la PC: Claude o una terminal, con qué cuenta, en qué carpeta y cómo arranca (modelo,
/// pensamiento, carga y pantalla completa). Tiene los mismos campos que el formulario de la PC. Los orquestadores se
/// crean desde la PC (la pestaña Orquestadores está en desarrollo).
///
/// Con `tarjeta` es la variante «sesión con una tarjeta de Jira»: siempre es Claude, el servidor arma el primer mensaje con
/// el detalle de la tarjeta y deja la sesión vinculada a ella. Se piden menos campos porque ese camino no acepta modelo ni
/// arranque: mejor no mostrarlos que dejar que parezcan funcionar.
class NuevaSesion extends StatefulWidget {
  const NuevaSesion({
    super.key,
    required this.api,
    required this.controlador,
    this.tarjeta,
    this.cuentaJira,
    this.revision,
  });

  final Api api;
  final Controlador controlador;
  final TarjetaJira? tarjeta;
  final String? cuentaJira;

  /// Variante «revisar un PR»: siempre es Claude y el servidor arma el primer mensaje con el revisor elegido.
  final PedidoRevision? revision;

  @override
  State<NuevaSesion> createState() => _NuevaSesionState();
}

class _NuevaSesionState extends State<NuevaSesion> {
  String _tipo = 'claude';
  String? _cuenta;
  String _carpeta = '';

  /// Lo que dice la PC de la carpeta elegida cuando es un repo de git (rama y raíz); null si no lo es o todavía no se sabe.
  Map<String, dynamic>? _repo;
  bool _conWorktree = false;

  /// Carpeta con la que abre el selector cuando todavía no se eligió ninguna (la base que informa la PC).
  String _carpetaBase = '';
  String _modelo = '';
  String _esfuerzo = '';
  String _arranque = '';
  String? _workspace;
  bool _completa = false;
  bool _abriendo = false;
  final _nombre = TextEditingController();
  CatalogoModelos? _catalogo;
  bool _modelosFallaron = false;
  final Map<String, InfoCuenta> _info = {};
  List<String> _recientes = const [];

  /// Conversaciones que ya hay en la carpeta elegida (de cualquier cuenta): se avisa para poder retomar una en vez de abrir
  /// una sesión vacía y después buscarla en el historial.
  List<ChatRetomable> _chatsCarpeta = const [];

  // Lo que había al abrir: sirve para saber si la persona cambió algo y avisarle antes de descartarlo al salir.
  String? _cuentaInicial;
  String? _workspaceInicial;
  String _nombreInicial = '';

  bool get _conTarjeta => widget.tarjeta != null && widget.cuentaJira != null;
  bool get _conPr => widget.revision != null;

  /// Con tarjeta o con PR el servidor arma el primer mensaje y no acepta tipo, modelo ni arranque: no se muestran.
  bool get _conPedido => _conTarjeta || _conPr;

  List<Cuenta> get _cuentas => widget.controlador.cuentas;
  List<Workspace> get _workspaces =>
      widget.controlador.estado?.workspaces ?? const [];

  @override
  void initState() {
    super.initState();
    // No se precarga nada que la persona no pidió: con una sola opción posible no hay nada que elegir y queda puesta;
    // con varias hay que elegir, aunque una sea la «por defecto» de la PC.
    _cuenta = _cuentas.length == 1 ? _cuentas.first.nombre : null;
    _workspace = _workspaces.length == 1 ? _workspaces.first.id : null;
    _cuentaInicial = _cuenta;
    _workspaceInicial = _workspace;
    final rv = widget.revision;
    if (rv != null) {
      // La cuenta sugerida por el revisor queda puesta si existe; si no, se elige como siempre.
      if (_cuentas.any((c) => c.nombre == rv.revisor.cuenta)) {
        _cuenta = rv.revisor.cuenta;
      }
      _cuentaInicial = _cuenta;
      _nombre.text = 'PR #${rv.pr.numero} · ${rv.pr.nombreRepo}';
    }
    final t = widget.tarjeta;
    if (t != null) {
      final nombre = '${t.clave} · ${t.titulo}';
      _nombre.text = nombre.length > 60 ? nombre.substring(0, 60) : nombre;
    }
    _nombreInicial = _nombre.text;
    _cargarCarpetas();
    _cargarModelos();
    _cargarInfoDeCuentas();
  }

  @override
  void dispose() {
    _nombre.dispose();
    super.dispose();
  }

  /// Las carpetas recientes quedan a un toque, pero ninguna se elige sola: la carpeta la decide la persona.
  Future<void> _cargarCarpetas() async {
    try {
      final j = await widget.api.obtener('/api/dirs') as Map<String, dynamic>;
      final rec = [
        for (final r in (j['recent'] as List? ?? const [])) r as String,
      ];
      if (!mounted) return;
      setState(() {
        _recientes = rec;
        _carpetaBase = j['path'] as String? ?? '';
      });
    } catch (_) {
      // sin sugerencias: se elige a mano
    }
  }

  Future<void> _cargarModelos() async {
    final cuenta = _cuenta;
    if (cuenta == null) return;
    setState(() {
      _catalogo = null;
      _modelosFallaron = false;
    });
    try {
      final j = await widget.api.obtener(
        '/api/profiles/$cuenta/models',
      ) as Map<String, dynamic>;
      final c = CatalogoModelos.desde(j);
      if (!mounted || cuenta != _cuenta) return;
      setState(() {
        _catalogo = c;
        if (_modelo.isNotEmpty && c.efectivo(_modelo) == null) _modelo = '';
        _ajustarEsfuerzo();
      });
    } catch (_) {
      if (mounted && cuenta == _cuenta) {
        setState(() => _modelosFallaron = true);
      }
    }
  }

  /// Plan y correo de cada cuenta. El servidor tarda cerca de un segundo por cuenta: se piden todas a la vez y cada una
  /// aparece cuando llega; mientras tanto el selector muestra solo el nombre.
  void _cargarInfoDeCuentas() {
    for (final c in _cuentas) {
      unawaited(() async {
        try {
          final j = await widget.api.obtener(
            '/api/profiles/${c.nombre}/auth',
          ) as Map<String, dynamic>;
          if (mounted) setState(() => _info[c.nombre] = InfoCuenta.desde(j));
        } catch (_) {
          // sin plan ni correo: se ve igual la cuenta
        }
      }());
    }
  }

  /// Si el nivel de pensamiento elegido no existe en el modelo, vuelve al de defecto.
  void _ajustarEsfuerzo() {
    final m = _catalogo?.efectivo(_modelo);
    if (!(m?.esfuerzos ?? const []).contains(_esfuerzo)) _esfuerzo = '';
  }

  String _corto(String ruta) {
    final partes = ruta.split('/').where((p) => p.isNotEmpty).toList();
    return partes.isEmpty
        ? ruta
        : (partes.length <= 2
              ? ruta
              : '…/${partes.sublist(partes.length - 2).join('/')}');
  }

  /// Cambia la carpeta y le pregunta a la PC si es un repo de git: de ser así se ofrece abrir la sesión en un worktree nuevo.
  Future<void> _ponerCarpeta(String r) async {
    setState(() {
      _carpeta = r;
      _repo = null;
      _conWorktree = false;
      _chatsCarpeta = const [];
    });
    _buscarChats(r);
    try {
      final j = await widget.api.obtener(
        '/api/repo?path=${Uri.encodeQueryComponent(r)}',
      ) as Map<String, dynamic>;
      if (mounted && _carpeta == r && j['repo'] == true) {
        setState(() => _repo = j);
      }
    } catch (_) {
      // Sin saberlo no se ofrece: la sesión se abre normal.
    }
  }

  Future<void> _buscarChats(String r) async {
    try {
      final j = await widget.api.obtener(
        '/api/m/chats?cwd=${Uri.encodeQueryComponent(r)}',
      ) as List;
      if (mounted && _carpeta == r) {
        setState(() {
          _chatsCarpeta = [
            for (final c in j) ChatRetomable.desde(c as Map<String, dynamic>),
          ];
        });
      }
    } catch (_) {
      // Sin saberlo no se avisa: la sesión se abre normal.
    }
  }

  Future<void> _elegirCarpeta() async {
    final r = await showModalBottomSheet<String>(
      context: context,
      backgroundColor: C.surface,
      isScrollControlled: true,
      builder: (_) => ElegirCarpeta(
        api: widget.api,
        inicial: _carpeta.isEmpty ? _carpetaBase : _carpeta,
      ),
    );
    if (r != null && mounted) _ponerCarpeta(r);
  }

  /// Hay algo cargado que se perdería al salir. Elegir una cuenta o carpeta ya cuenta: costó varios toques.
  bool get _hayCambios =>
      _cuenta != _cuentaInicial ||
      _workspace != _workspaceInicial ||
      _carpeta.isNotEmpty ||
      _modelo.isNotEmpty ||
      _esfuerzo.isNotEmpty ||
      _arranque.isNotEmpty ||
      _completa ||
      _tipo != 'claude' ||
      _nombre.text != _nombreInicial;

  /// Sale de la pantalla; si hay datos cargados pide confirmar antes de tirarlos.
  Future<void> _salir() async {
    if (_abriendo) return;
    if (_hayCambios &&
        !await confirmarAccion(
          context,
          titulo: T.descartarSesionNueva,
          detalle: T.descartarSesionNuevaDetalle,
          accion: T.descartar,
        )) {
      return;
    }
    if (mounted) Navigator.of(context).pop();
  }

  Future<void> _abrir() async {
    final nav = Navigator.of(context);
    final mensajes = ScaffoldMessenger.of(context);
    setState(() => _abriendo = true);
    final claude = _tipo == 'claude';
    final nombre = _nombre.text.trim();
    try {
      final Map<String, dynamic> j =
          (_conPr
                  ? await widget.api.enviar(
                      'POST',
                      '${widget.revision!.pr.ruta}/agent',
                      {
                        'reviewer': widget.revision!.revisor.nombre,
                        'profile': _cuenta,
                        'cwd': _carpeta,
                        if (_workspace != null) 'workspace': _workspace,
                        if (nombre.isNotEmpty) 'name': nombre,
                      },
                    )
                  : _conTarjeta
                  ? await widget.api.enviar('POST', '/api/m/jira/open', {
                      'account': widget.cuentaJira,
                      'key': widget.tarjeta!.clave,
                      'profile': _cuenta,
                      'cwd': _carpeta,
                      if (_workspace != null) 'workspace': _workspace,
                      if (nombre.isNotEmpty) 'name': nombre,
                    })
                  : await widget.api.enviar('POST', '/api/sessions', {
                      'kind': _tipo,
                      'profile': _cuenta,
                      'cwd': _carpeta,
                      if (_workspace != null) 'workspace': _workspace,
                      if (nombre.isNotEmpty) 'name': nombre,
                      if (_conWorktree) 'worktree': true,
                      if (claude && _modelo.isNotEmpty) 'model': _modelo,
                      if (claude && _esfuerzo.isNotEmpty) 'effort': _esfuerzo,
                      if (claude && _arranque.isNotEmpty) 'runtime': _arranque,
                      'fullscreen': _completa && claude,
                    }))
              as Map<String, dynamic>;
      await widget.controlador.refrescar();
      nav.pop(j['id'] as String);
    } on ApiError catch (e) {
      mensajes.showSnackBar(
        SnackBar(
          content: Text(e.message.isEmpty ? T.noSePudoAbrir : e.message),
        ),
      );
      if (mounted) setState(() => _abriendo = false);
    } catch (_) {
      mensajes.showSnackBar(const SnackBar(content: Text(T.noSePudoAbrir)));
      if (mounted) setState(() => _abriendo = false);
    }
  }

  /// Retoma una conversación ya cerrada de cualquier cuenta y carpeta: abre una sola sesión con `resume`, en la carpeta y con
  /// la cuenta que la crearon (la elegida arriba solo sirve de filtro inicial). Sin pasar antes por una sesión vacía.
  Future<void> _retomar({String? carpeta}) async {
    final nav = Navigator.of(context);
    final mensajes = ScaffoldMessenger.of(context);
    final c = await elegirChatARetomar(
      context,
      widget.api,
      _cuentas,
      cuenta: _cuenta,
      carpeta: carpeta,
    );
    if (c == null || !mounted) return;
    setState(() => _abriendo = true);
    final nombre = _nombre.text.trim();
    try {
      final j = await widget.api.enviar('POST', '/api/sessions', {
        'kind': 'claude',
        'profile': c.cuenta,
        'cwd': c.carpeta,
        'resume': c.id,
        if (_workspace != null) 'workspace': _workspace,
        if (nombre.isNotEmpty) 'name': nombre,
      }) as Map<String, dynamic>;
      await widget.controlador.refrescar();
      nav.pop(j['id'] as String);
    } on ApiError catch (e) {
      mensajes.showSnackBar(
        SnackBar(
          content: Text(e.message.isEmpty ? T.noSePudoAbrir : e.message),
        ),
      );
      if (mounted) setState(() => _abriendo = false);
    } catch (_) {
      mensajes.showSnackBar(const SnackBar(content: Text(T.noSePudoAbrir)));
      if (mounted) setState(() => _abriendo = false);
    }
  }

  // ---- selectores

  String _tituloDeCuenta(Cuenta c) {
    final plan = _info[c.nombre]?.planLegible ?? '';
    return [
      c.etiqueta,
      if (c.porDefecto) T.porDefecto,
      if (plan.isNotEmpty) plan,
    ].join(' · ');
  }

  Future<void> _elegirCuenta() async {
    final v = await elegirDe(context, T.cuenta, [
      for (final c in _cuentas)
        Opcion(c.nombre, _tituloDeCuenta(c), detalle: _info[c.nombre]?.linea),
    ], _cuenta ?? '');
    if (v == null || v == _cuenta || !mounted) return;
    setState(() {
      _cuenta = v;
      _catalogo = null;
      _modelo = '';
      _esfuerzo = '';
    });
    _cargarModelos();
  }

  Future<void> _elegirModelo() async {
    final c = _catalogo;
    if (c == null) return;
    final v = await elegirDe(context, T.modelo, [
      Opcion(
        '',
        T.modeloPorDefecto(c.deHoy?.etiqueta ?? ''),
        detalle: c.deHoy?.descripcion,
      ),
      for (final m in c.modelos.where((m) => !m.masModelos))
        Opcion(m.valor, m.etiqueta, detalle: m.descripcion),
      for (final m in c.modelos.where((m) => m.masModelos))
        Opcion(
          m.valor,
          m.etiqueta,
          detalle: m.descripcion,
          seccion: T.masModelos,
        ),
    ], _modelo);
    if (v == null || !mounted) return;
    setState(() {
      _modelo = v;
      _ajustarEsfuerzo();
    });
  }

  Future<void> _elegirWorkspace() async {
    final v = await elegirDe(context, T.workspace, [
      for (final w in _workspaces) Opcion(w.id, w.nombre),
    ], _workspace ?? '');
    if (v != null && mounted) setState(() => _workspace = v);
  }

  // ---- secciones

  Widget _cuentaCampo() {
    final c = _cuentas.where((x) => x.nombre == _cuenta).firstOrNull;
    return CampoElegible(
      clave: const Key('campo-cuenta'),
      titulo: c == null ? T.elegiCuenta : _tituloDeCuenta(c),
      vacio: c == null,
      detalle: _info[_cuenta]?.linea,
      alTocar: _abriendo ? null : _elegirCuenta,
    );
  }

  /// Descripción del modelo elegido: lo que dice /model de Claude Code (qué es, contexto, salida máxima).
  String _infoDelModelo(OpcionModelo? m) {
    if (m == null) return '';
    return [
      m.descripcion,
      if (m.contexto > 0) T.contextoDe(abreviar(m.contexto)),
      if (m.salidaMax > 0) T.salidaMax(abreviar(m.salidaMax)),
      if (m.rapido) T.modoRapido,
    ].where((x) => x.isNotEmpty).join(' · ');
  }

  List<Widget> _modeloSeccion(TextTheme tt) {
    final c = _catalogo;
    if (_modelosFallaron) {
      return [const Rotulo(T.modelo), Text(T.sinModelos, style: tt.bodySmall)];
    }
    if (c == null) {
      return [
        const Rotulo(T.modelo),
        Text(T.cargandoModelos, style: tt.bodySmall),
      ];
    }
    final elegido = c.efectivo(_modelo);
    return [
      const Rotulo(T.modelo),
      CampoElegible(
        clave: const Key('campo-modelo'),
        titulo: _modelo.isEmpty
            ? T.modeloPorDefecto(c.deHoy?.etiqueta ?? '')
            : (elegido?.etiqueta ?? _modelo),
        alTocar: _abriendo ? null : _elegirModelo,
      ),
      if (_infoDelModelo(elegido).isNotEmpty)
        Padding(
          padding: const EdgeInsets.only(top: 6),
          child: Text(_infoDelModelo(elegido), style: tt.bodySmall),
        ),
      ..._pensamiento(elegido, tt),
    ];
  }

  /// Pensamiento: un interruptor «por defecto del modelo» y, solo si se apaga, una barra con una parada por nivel. Mezclar
  /// «por defecto» como una parada más de la barra confundía: no es un nivel, es no elegir.
  List<Widget> _pensamiento(OpcionModelo? m, TextTheme tt) {
    final niveles = m?.esfuerzos ?? const <String>[];
    if (niveles.isEmpty) return const [];
    String nombre(String v) => nivelesDePensamiento[v] ?? v;
    final porDefecto = _esfuerzo.isEmpty;
    final i = niveles.indexOf(_esfuerzo).clamp(0, niveles.length - 1);
    return [
      const Rotulo(T.pensamiento),
      SwitchListTile(
        key: const Key('pensamiento-defecto'),
        contentPadding: EdgeInsets.zero,
        title: Text(
          T.pensamientoPorDefecto(nombre(m!.esfuerzoPorDefecto)),
          key: const Key('pensamiento-actual'),
        ),
        value: porDefecto,
        onChanged: _abriendo
            ? null
            : (v) => setState(() {
                // Al apagarlo se arranca en el nivel que ya usaba el modelo, no en uno al azar.
                _esfuerzo = v
                    ? ''
                    : (niveles.contains(m.esfuerzoPorDefecto)
                          ? m.esfuerzoPorDefecto
                          : niveles.first);
              }),
      ),
      if (!porDefecto) ...[
        Text(
          nombre(_esfuerzo),
          key: const Key('pensamiento-nivel'),
          style: tt.bodyMedium,
        ),
        if (niveles.length > 1)
          Slider(
            key: const Key('pensamiento'),
            value: i.toDouble(),
            min: 0,
            max: (niveles.length - 1).toDouble(),
            divisions: niveles.length - 1,
            label: nombre(_esfuerzo),
            onChanged: _abriendo
                ? null
                : (v) => setState(() => _esfuerzo = niveles[v.round()]),
          ),
        if (niveles.length > 1)
          Row(
            mainAxisAlignment: MainAxisAlignment.spaceBetween,
            children: [
              for (final p in niveles)
                Text(nombre(p), style: TextStyle(color: C.mute, fontSize: 10)),
            ],
          ),
      ],
    ];
  }

  List<Widget> _arranqueSeccion(TextTheme tt) => [
    const Rotulo(T.arranque),
    Segmentos<String>(
      valor: _arranque,
      opciones: const {
        '': T.arranqueCompleto,
        'lean': T.arranqueLiviano,
        'diagnostic': T.arranqueDiagnostico,
      },
      alElegir: (v) => setState(() => _arranque = v),
    ),
    Padding(
      padding: const EdgeInsets.only(top: 6),
      child: Text(switch (_arranque) {
        'lean' => T.arranqueLivianoNota,
        'diagnostic' => T.arranqueDiagnosticoNota,
        _ => T.arranqueCompletoNota,
      }, style: tt.bodySmall),
    ),
  ];

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    final puede =
        _cuenta != null &&
        _carpeta.isNotEmpty &&
        (_workspaces.length <= 1 || _workspace != null) &&
        (!_conWorktree || _nombre.text.trim().isNotEmpty) &&
        !_abriendo;
    final claude = _tipo == 'claude' && !_conPedido;
    final ws = _workspaces.where((w) => w.id == _workspace).firstOrNull;
    return PopScope(
      // El gesto de volver del sistema pasa por la misma pregunta que los botones.
      canPop: !_hayCambios || _abriendo,
      onPopInvokedWithResult: (salio, _) {
        if (!salio) _salir();
      },
      child: Scaffold(
        body: SafeArea(
          child: Column(
            children: [
              Padding(
                padding: const EdgeInsets.fromLTRB(4, 6, 14, 4),
                child: Row(
                  children: [
                    IconButton(
                      tooltip: T.volver,
                      onPressed: _salir,
                      icon: const Icon(Icons.arrow_back),
                      constraints: const BoxConstraints(
                        minWidth: 44,
                        minHeight: 44,
                      ),
                    ),
                    Text(
                      _conPr
                          ? T.prsSesionConPr
                          : _conTarjeta
                          ? T.sesionConTarjeta
                          : T.nuevaSesion,
                      style: tt.titleLarge,
                    ),
                  ],
                ),
              ),
              Expanded(
                child: ListView(
                  padding: const EdgeInsets.fromLTRB(16, 4, 16, 16),
                  children: [
                    if (_conPr) ...[
                      Text(
                        '${widget.revision!.pr.repo} #${widget.revision!.pr.numero} · ${widget.revision!.pr.titulo}',
                        key: const Key('pr-elegido'),
                        style: tt.titleSmall,
                      ),
                      const SizedBox(height: 4),
                      Text(
                        'Revisor: ${widget.revision!.revisor.nombre}. ${T.prsSesionConPrNota}',
                        style: tt.bodySmall,
                      ),
                    ] else if (_conTarjeta) ...[
                      Text(
                        '${widget.tarjeta!.clave} · ${widget.tarjeta!.titulo}',
                        key: const Key('tarjeta-elegida'),
                        style: tt.titleSmall,
                      ),
                      const SizedBox(height: 4),
                      Text(T.sesionConTarjetaNota, style: tt.bodySmall),
                    ] else ...[
                      OutlinedButton.icon(
                        key: const Key('retomar-chat'),
                        onPressed: _abriendo ? null : _retomar,
                        icon: const Icon(Icons.history),
                        label: const Text(T.retomarChat),
                      ),
                      const Rotulo(T.tipo),
                      Segmentos<String>(
                        valor: _tipo,
                        opciones: const {
                          'claude': T.tipoClaude,
                          'shell': T.tipoShell,
                        },
                        alElegir: (v) => setState(() => _tipo = v),
                      ),
                    ],
                    const Rotulo(T.cuenta),
                    _cuentaCampo(),
                    const Rotulo(T.carpeta),
                    CampoElegible(
                      clave: const Key('campo-carpeta'),
                      titulo: _carpeta.isEmpty
                          ? T.elegiCarpeta
                          : _corto(_carpeta),
                      vacio: _carpeta.isEmpty,
                      alTocar: _abriendo ? null : _elegirCarpeta,
                    ),
                    if (_recientes.length > 1)
                      Padding(
                        padding: const EdgeInsets.only(top: 8),
                        child: Wrap(
                          spacing: 6,
                          runSpacing: 6,
                          children: [
                            for (final r in _recientes.take(5))
                              ActionChip(
                                label: Text(
                                  r
                                          .split('/')
                                          .where((p) => p.isNotEmpty)
                                          .lastOrNull ??
                                      r,
                                  style: const TextStyle(fontSize: 11),
                                ),
                                onPressed: () => _ponerCarpeta(r),
                              ),
                          ],
                        ),
                      ),
                    if (_chatsCarpeta.isNotEmpty && !_conPedido)
                      Container(
                        key: const Key('carpeta-con-chats'),
                        margin: const EdgeInsets.only(top: 8),
                        padding: const EdgeInsets.fromLTRB(12, 8, 4, 8),
                        decoration: BoxDecoration(
                          color: C.surface,
                          borderRadius: BorderRadius.circular(12),
                          border: Border.all(color: C.line),
                        ),
                        child: Row(
                          children: [
                            Expanded(
                              child: Text(
                                T.carpetaConChats(_chatsCarpeta.length),
                                style: tt.bodySmall,
                              ),
                            ),
                            TextButton(
                              key: const Key('retomar-de-carpeta'),
                              onPressed: _abriendo
                                  ? null
                                  : () => _retomar(carpeta: _carpeta),
                              child: const Text(T.retomarEsta),
                            ),
                          ],
                        ),
                      ),
                    if (_repo != null && !_conPedido)
                      SwitchListTile(
                        key: const Key('worktree-nuevo'),
                        contentPadding: EdgeInsets.zero,
                        title: const Text(T.worktreeCrear),
                        subtitle: Text(
                          T.worktreeCrearDetalle,
                          style: tt.bodySmall,
                        ),
                        value: _conWorktree,
                        onChanged: _abriendo
                            ? null
                            : (v) => setState(() => _conWorktree = v),
                      ),
                    if (claude && _cuenta != null) ...[
                      ..._modeloSeccion(tt),
                      ..._arranqueSeccion(tt),
                      const SizedBox(height: 10),
                      SwitchListTile(
                        contentPadding: EdgeInsets.zero,
                        title: const Text(T.pantallaCompleta),
                        subtitle: Text(
                          T.pantallaCompletaDetalle,
                          style: tt.bodySmall,
                        ),
                        value: _completa,
                        onChanged: (v) => setState(() => _completa = v),
                      ),
                    ],
                    if (_workspaces.length > 1) ...[
                      const Rotulo(T.workspace),
                      CampoElegible(
                        clave: const Key('campo-workspace'),
                        titulo: ws?.nombre ?? T.elegiWorkspace,
                        vacio: ws == null,
                        alTocar: _abriendo ? null : _elegirWorkspace,
                      ),
                    ],
                    const Rotulo(T.nombre),
                    TextField(
                      controller: _nombre,
                      textCapitalization: TextCapitalization.sentences,
                      // Con un worktree el nombre es obligatorio: hay que reevaluar si se puede abrir al escribir.
                      onChanged: _conWorktree ? (_) => setState(() {}) : null,
                      decoration: InputDecoration(
                        hintText: _conWorktree
                            ? T.nombreAyudaWorktree
                            : T.nombreAyuda,
                        isDense: true,
                      ),
                    ),
                  ],
                ),
              ),
              Padding(
                padding: const EdgeInsets.fromLTRB(16, 8, 16, 12),
                child: Row(
                  children: [
                    Expanded(
                      child: OutlinedButton(
                        onPressed: _abriendo ? null : _salir,
                        child: const Text(T.cancelar),
                      ),
                    ),
                    const SizedBox(width: 10),
                    Expanded(
                      flex: 2,
                      child: FilledButton(
                        onPressed: puede ? _abrir : null,
                        child: Text(_abriendo ? T.abriendo : T.abrirSesion),
                      ),
                    ),
                  ],
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
