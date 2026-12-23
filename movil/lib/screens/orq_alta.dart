import 'dart:async';

import 'package:flutter/material.dart';

import '../api.dart';
import '../controlador.dart';
import '../modelos.dart';
import '../modelos_orq.dart';
import '../textos.dart';
import '../widgets.dart' show confirmarAccion;
import '../theme.dart';
import 'campos.dart';
import 'orq_limites.dart';
import 'orquestadores.dart' show modeloCorto, ultimaCarpeta;

/// Lo que se ajusta de un rol solo para esta corrida. Vacío o cero = lo que dice el rol.
class _Ajuste {
  const _Ajuste({this.modelo = '', this.esfuerzo = '', this.pasos = 0});

  final String modelo;
  final String esfuerzo;
  final int pasos;

  bool get vacio => modelo.isEmpty && esfuerzo.isEmpty && pasos == 0;
}

/// Una carpeta donde el orquestador puede trabajar, con sus reglas. Mutable porque se edita en la pantalla.
/// [acceso] dice, rol por rol, cómo trabaja ahí: 'edit' o 'read'. Un rol sin entrada no entra a esa carpeta.
class _Carpeta {
  _Carpeta(this.ruta);

  final String ruta;
  final Map<String, String> acceso = {};
}

/// Crea un orquestador desde el celular en tres pasos: nombre, cuenta y modelo; carpetas y roles; límites y resumen.
/// Es el mismo orquestador que se crea en la PC (plantilla de coordinador): lo único que no se edita acá son los roles
/// de la biblioteca, que se crean en la PC. Devuelve el id de la sesión creada.
class OrqAlta extends StatefulWidget {
  const OrqAlta({super.key, required this.api, required this.controlador});

  final Api api;
  final Controlador controlador;

  @override
  State<OrqAlta> createState() => _OrqAltaState();
}

class _OrqAltaState extends State<OrqAlta> {
  int _paso = 0;
  bool _creando = false;

  // paso 1
  final _nombre = TextEditingController();
  String? _cuenta;
  String? _workspace;
  String _modelo = '';
  String _esfuerzo = '';
  String _base = '';
  CatalogoModelos? _catalogo;
  bool _modelosFallaron = false;
  final Map<String, InfoCuenta> _info = {};
  List<String> _recientes = const [];

  // paso 2
  final List<_Carpeta> _carpetas = [];
  BibliotecaOrq? _biblioteca;
  bool _bibliotecaFallo = false;
  final Set<String> _roles = {};
  final Map<String, _Ajuste> _ajustes = {};

  // paso 3
  LimitesOrq _limites = const LimitesOrq();

  List<Cuenta> get _cuentas => widget.controlador.cuentas;
  List<Workspace> get _workspaces =>
      widget.controlador.estado?.workspaces ?? const [];

  @override
  void initState() {
    super.initState();
    // No se precarga nada que la persona no pidió: con una sola opción no hay nada que elegir y queda puesta; con varias
    // hay que elegir, aunque una sea la «por defecto» de la PC.
    _cuenta = _cuentas.length == 1 ? _cuentas.first.nombre : null;
    _workspace = _workspaces.length == 1 ? _workspaces.first.id : null;
    _cargarBase();
    _cargarModelos();
    _cargarInfoDeCuentas();
    _cargarBiblioteca();
  }

  @override
  void dispose() {
    _nombre.dispose();
    super.dispose();
  }

  Future<void> _cargarBase() async {
    try {
      final j = await widget.api.obtener('/api/dirs') as Map<String, dynamic>;
      final rec = [
        for (final r in (j['recent'] as List? ?? const [])) r as String,
      ];
      if (!mounted) return;
      setState(() {
        _recientes = rec;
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
      if (mounted && cuenta == _cuenta) setState(() => _modelosFallaron = true);
    }
  }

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

  Future<void> _cargarBiblioteca() async {
    try {
      final b = await widget.controlador.bibliotecaOrq();
      if (!mounted) return;
      setState(() {
        _biblioteca = b;
        _limites = b.limites;
      });
    } catch (_) {
      if (mounted) setState(() => _bibliotecaFallo = true);
    }
  }

  void _ajustarEsfuerzo() {
    final m = _catalogo?.efectivo(_modelo);
    if (!(m?.esfuerzos ?? const []).contains(_esfuerzo)) _esfuerzo = '';
  }

  bool get _paso1Listo =>
      _nombre.text.trim().isNotEmpty &&
      _cuenta != null &&
      _base.isNotEmpty &&
      (_workspaces.length <= 1 || _workspace != null);

  /// Hay algo cargado que se perdería al salir.
  bool get _hayCambios =>
      _paso > 0 ||
      _nombre.text.isNotEmpty ||
      (_cuentas.length > 1 && _cuenta != null) ||
      _base.isNotEmpty ||
      _carpetas.isNotEmpty ||
      _modelo.isNotEmpty ||
      _esfuerzo.isNotEmpty;

  /// Sale de la pantalla; si hay datos cargados pide confirmar antes de tirarlos.
  Future<void> _salir() async {
    if (_creando) return;
    if (_hayCambios &&
        !await confirmarAccion(
          context,
          titulo: T.descartarSesionNueva,
          detalle: T.descartarOrqDetalle,
          accion: T.descartar,
        )) {
      return;
    }
    if (mounted) Navigator.of(context).pop();
  }

  /// «Volver» retrocede un paso; recién desde el primero sale (con la misma pregunta).
  void _atras() {
    if (_creando) return;
    if (_paso > 0) {
      setState(() => _paso--);
    } else {
      _salir();
    }
  }

  bool get _puedeSeguir => switch (_paso) {
    0 => _paso1Listo,
    1 => _roles.isNotEmpty,
    _ => true,
  };

  // ---- pedidos

  Map<String, Object> _config() {
    final repos = [
      for (final c in _carpetas)
        if (c.acceso.isNotEmpty)
          {
            'path': c.ruta,
            'readOnly': false,
            'roles': c.acceso.keys.toList(),
            'access': c.acceso,
          },
    ];
    final tune = {
      for (final e in _ajustes.entries)
        if (_roles.contains(e.key) && !e.value.vacio)
          e.key: {
            if (e.value.modelo.isNotEmpty) 'model': e.value.modelo,
            if (e.value.esfuerzo.isNotEmpty) 'effort': e.value.esfuerzo,
            if (e.value.pasos != 0) 'maxTurns': e.value.pasos,
          },
    };
    return {
      'maxParallel': _limites.enParalelo,
      'maxTotal': _limites.total,
      'timeoutSec': _limites.tiempoSeg,
      'maxTurns': _limites.pasos,
      'quotaPct': _limites.cuotaPct,
      'maxRounds': _limites.rondas,
      'mode': 'edit',
      'accounts': <String>[],
      'folders': [for (final c in _carpetas) c.ruta],
      'roles': _roles.toList(),
      'repos': repos,
      'roleTune': tune,
      'coordinator': true,
    };
  }

  Future<void> _crear() async {
    final nav = Navigator.of(context);
    final msj = ScaffoldMessenger.of(context);
    final ws = _workspace;
    setState(() => _creando = true);
    try {
      final j = await widget.api.enviar('POST', '/api/sessions', {
        'kind': 'claude',
        'profile': _cuenta,
        'cwd': _base,
        'workspace': ?ws,
        'name': _nombre.text.trim(),
        if (_modelo.isNotEmpty) 'model': _modelo,
        if (_esfuerzo.isNotEmpty) 'effort': _esfuerzo,
        'orchestrator': _config(),
      }) as Map<String, dynamic>;
      await widget.controlador.refrescar();
      nav.pop(j['id'] as String);
    } on ApiError catch (e) {
      msj.showSnackBar(
        SnackBar(
          content: Text(e.message.isEmpty ? T.orqNoSePudoCrear : e.message),
        ),
      );
      if (mounted) setState(() => _creando = false);
    } catch (_) {
      msj.showSnackBar(const SnackBar(content: Text(T.orqNoSePudoCrear)));
      if (mounted) setState(() => _creando = false);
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
    setState(() => _cuenta = v);
    _cargarModelos();
  }

  List<Opcion> _opcionesDeModelo(CatalogoModelos c, {String porDefecto = ''}) =>
      [
        Opcion(
          '',
          porDefecto.isEmpty
              ? T.modeloPorDefecto(c.deHoy?.etiqueta ?? '')
              : porDefecto,
          detalle: porDefecto.isEmpty ? c.deHoy?.descripcion : null,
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
      ];

  Future<void> _elegirModelo() async {
    final c = _catalogo;
    if (c == null) return;
    final v = await elegirDe(
      context,
      T.orqModeloOrq,
      _opcionesDeModelo(c),
      _modelo,
    );
    if (v == null || !mounted) return;
    setState(() {
      _modelo = v;
      _ajustarEsfuerzo();
    });
  }

  Future<void> _elegirBase() async {
    final r = await showModalBottomSheet<String>(
      context: context,
      backgroundColor: C.surface,
      isScrollControlled: true,
      builder: (_) => ElegirCarpeta(api: widget.api, inicial: _base),
    );
    if (r != null && mounted) setState(() => _base = r);
  }

  /// Los roles de la corrida son los que trabajan en alguna carpeta: no hay una lista aparte que mantener.
  void _sincronizarRoles() {
    _roles
      ..clear()
      ..addAll({for (final c in _carpetas) ...c.acceso.keys});
  }

  Future<void> _elegirWorkspace() async {
    final v = await elegirDe(context, T.workspace, [
      for (final w in _workspaces) Opcion(w.id, w.nombre),
    ], _workspace ?? '');
    if (v != null && mounted) setState(() => _workspace = v);
  }

  Future<void> _agregarCarpeta() async {
    final r = await showModalBottomSheet<String>(
      context: context,
      backgroundColor: C.surface,
      isScrollControlled: true,
      builder: (_) => ElegirCarpeta(api: widget.api, inicial: _base),
    );
    if (r == null || !mounted || _carpetas.any((c) => c.ruta == r)) return;
    final nueva = _Carpeta(r);
    // La primera carpeta arranca con los roles que la PC marca por defecto (lo que se parametrizó en Ajustes); las demás,
    // vacías: repartir los mismos roles en todas sería mezclar back con front.
    final b = _biblioteca;
    if (_carpetas.isEmpty && b != null) {
      for (final rol in b.roles.where(
        (x) => b.rolesPorDefecto.contains(x.nombre),
      )) {
        nueva.acceso[rol.nombre] = rol.modo == 'read' ? 'read' : 'edit';
      }
    }
    setState(() {
      _carpetas.add(nueva);
      _sincronizarRoles();
    });
  }

  /// Los roles en uso con lo que van a usar; cada uno abre su ajuste. Va en una hoja para que el paso no se haga largo.
  Future<void> _hojaAjustes(List<RolOrq> enUso) => showModalBottomSheet<void>(
    context: context,
    backgroundColor: C.surface,
    isScrollControlled: true,
    builder: (_) => StatefulBuilder(
      builder: (ctx, refrescar) => SafeArea(
        child: ListView(
          shrinkWrap: true,
          padding: const EdgeInsets.fromLTRB(20, 16, 12, 16),
          children: [
            Text(T.orqAjustesRol, style: Theme.of(ctx).textTheme.titleMedium),
            const SizedBox(height: 6),
            for (final r in enUso)
              _FilaAjuste(
                rol: r,
                ajuste: _ajustes[r.nombre] ?? const _Ajuste(),
                alAjustar: () async {
                  await _ajustarRol(r);
                  refrescar(() {});
                },
              ),
          ],
        ),
      ),
    ),
  );

  Future<void> _ajustarRol(RolOrq rol) async {
    final r = await showModalBottomSheet<_Ajuste>(
      context: context,
      backgroundColor: C.surface,
      isScrollControlled: true,
      builder: (_) => _HojaRol(
        rol: rol,
        catalogo: _catalogo,
        actual: _ajustes[rol.nombre] ?? const _Ajuste(),
      ),
    );
    if (r != null && mounted) setState(() => _ajustes[rol.nombre] = r);
  }

  // ---- pasos

  Widget _paso1(TextTheme tt) {
    final cuenta = _cuentas.where((x) => x.nombre == _cuenta).firstOrNull;
    final c = _catalogo;
    final elegido = c?.efectivo(_modelo);
    final niveles = elegido?.esfuerzos ?? const <String>[];
    final pasos = ['', ...niveles];
    String rotulo(String v) => v.isEmpty
        ? T.pensamientoPorDefecto(
            nivelesDePensamiento[elegido?.esfuerzoPorDefecto] ??
                elegido?.esfuerzoPorDefecto ??
                '',
          )
        : (nivelesDePensamiento[v] ?? v);
    final i = pasos.indexOf(_esfuerzo).clamp(0, pasos.length - 1);
    return ListView(
      key: const Key('orq-paso-1'),
      padding: const EdgeInsets.fromLTRB(20, 4, 20, 16),
      children: [
        const Rotulo(T.nombre),
        TextField(
          key: const Key('orq-nombre'),
          controller: _nombre,
          textCapitalization: TextCapitalization.sentences,
          onChanged: (_) => setState(() {}),
          decoration: const InputDecoration(
            hintText: T.nombreAyuda,
            isDense: true,
          ),
        ),
        const Rotulo(T.cuenta),
        CampoElegible(
          clave: const Key('orq-cuenta'),
          titulo: cuenta == null ? T.elegiCuenta : _tituloDeCuenta(cuenta),
          vacio: cuenta == null,
          detalle: _info[_cuenta]?.linea,
          alTocar: _cuentas.length > 1 ? _elegirCuenta : null,
        ),
        if (_workspaces.length > 1) ...[
          const Rotulo(T.workspace),
          CampoElegible(
            clave: const Key('orq-workspace'),
            titulo:
                _workspaces
                    .where((w) => w.id == _workspace)
                    .firstOrNull
                    ?.nombre ??
                T.elegiWorkspace,
            vacio: _workspace == null,
            alTocar: _elegirWorkspace,
          ),
        ],
        Padding(
          padding: const EdgeInsets.only(top: 6),
          child: Text(
            '${T.orqCuentasDisponibles(_cuentas.length)}. ${T.orqCuentaNota}',
            style: tt.bodySmall,
          ),
        ),
        const Rotulo(T.orqModeloOrq),
        if (_modelosFallaron)
          Text(T.sinModelos, style: tt.bodySmall)
        else if (c == null)
          Text(T.cargandoModelos, style: tt.bodySmall)
        else ...[
          CampoElegible(
            clave: const Key('orq-modelo'),
            titulo: _modelo.isEmpty
                ? T.modeloPorDefecto(c.deHoy?.etiqueta ?? '')
                : (elegido?.etiqueta ?? _modelo),
            detalle: elegido?.descripcion,
            alTocar: _elegirModelo,
          ),
          if (niveles.isNotEmpty) ...[
            const Rotulo(T.pensamiento),
            Text(
              rotulo(_esfuerzo),
              key: const Key('orq-esfuerzo-actual'),
              style: tt.bodyMedium,
            ),
            Slider(
              key: const Key('orq-esfuerzo'),
              value: i.toDouble(),
              min: 0,
              max: (pasos.length - 1).toDouble(),
              divisions: pasos.length - 1,
              onChanged: (v) => setState(() => _esfuerzo = pasos[v.round()]),
            ),
            Row(
              mainAxisAlignment: MainAxisAlignment.spaceBetween,
              children: [
                for (final p in pasos)
                  Text(
                    p.isEmpty ? T.defecto : (nivelesDePensamiento[p] ?? p),
                    style: TextStyle(color: C.mute, fontSize: 10),
                  ),
              ],
            ),
            Padding(
              padding: const EdgeInsets.only(top: 6),
              child: Text(T.orqEsfuerzoNota, style: tt.bodySmall),
            ),
          ],
        ],
        const Rotulo(T.orqBase),
        CampoElegible(
          clave: const Key('orq-base'),
          titulo: _base.isEmpty ? T.elegiCarpeta : _base,
          vacio: _base.isEmpty,
          alTocar: _elegirBase,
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
                      ultimaCarpeta(r),
                      style: const TextStyle(fontSize: 11),
                    ),
                    onPressed: () => setState(() => _base = r),
                  ),
              ],
            ),
          ),
        Padding(
          padding: const EdgeInsets.only(top: 6),
          child: Text(T.orqBaseNota, style: tt.bodySmall),
        ),
      ],
    );
  }

  Widget _paso2(TextTheme tt) {
    final b = _biblioteca;
    final enUso = [
      for (final r in b?.roles ?? const <RolOrq>[])
        if (_roles.contains(r.nombre)) r,
    ];
    return ListView(
      key: const Key('orq-paso-2'),
      padding: const EdgeInsets.fromLTRB(20, 4, 20, 16),
      children: [
        const Rotulo(T.orqBase),
        Text(_base, style: mono),
        Padding(
          padding: const EdgeInsets.only(top: 4),
          child: Text(T.orqBaseNota, style: tt.bodySmall),
        ),
        const Rotulo(T.orqCarpetas),
        Text(T.orqCarpetasAyuda, style: tt.bodySmall),
        const SizedBox(height: 10),
        if (_bibliotecaFallo || (b != null && b.roles.isEmpty))
          Text(T.orqRolesVacio, style: tt.bodySmall)
        else if (b == null)
          Text(T.cargandoModelos, style: tt.bodySmall)
        else
          for (final c in _carpetas)
            Padding(
              padding: const EdgeInsets.only(bottom: 10),
              child: _TarjetaCarpeta(
                carpeta: c,
                roles: b.roles,
                alCambiar: () => setState(_sincronizarRoles),
                alQuitar: () => setState(() {
                  _carpetas.remove(c);
                  _sincronizarRoles();
                }),
              ),
            ),
        TextButton(
          key: const Key('orq-agregar-carpeta'),
          onPressed: _agregarCarpeta,
          child: const Text(T.orqAgregarCarpeta),
        ),
        if (enUso.isNotEmpty)
          InkWell(
            key: const Key('orq-ajustes-rol'),
            onTap: () => _hojaAjustes(enUso),
            child: ConstrainedBox(
              constraints: const BoxConstraints(minHeight: 56),
              child: Row(
                children: [
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      mainAxisAlignment: MainAxisAlignment.center,
                      children: [
                        Text(T.orqAjustesRol, style: tt.bodyMedium),
                        Text(T.orqAjustesRolAyuda, style: tt.bodySmall),
                      ],
                    ),
                  ),
                  const Icon(Icons.chevron_right, size: 18),
                ],
              ),
            ),
          ),
      ],
    );
  }

  Widget _paso3(TextTheme tt) {
    final cuenta = _cuentas.where((x) => x.nombre == _cuenta).firstOrNull;
    final pct = widget.controlador.consumo[_cuenta]?.cincoHoras?.pct.round();
    final lectura = _carpetas.fold<int>(
      0,
      (n, c) => n + c.acceso.values.where((a) => a == 'read').length,
    );
    final c = _catalogo;
    final modelo = _modelo.isEmpty
        ? c?.deHoy?.etiqueta ?? ''
        : (c?.efectivo(_modelo)?.etiqueta ?? _modelo);
    final filas = <(String, String)>[
      (T.nombre, _nombre.text.trim()),
      (
        T.orqResCuentaModelo,
        [cuenta?.etiqueta ?? '', modelo].where((x) => x.isNotEmpty).join(' · '),
      ),
      (T.orqResCarpetas, T.orqResCarpetasVal(_carpetas.length, lectura)),
      (T.orqResRoles, '${_roles.length}'),
      (T.orqResFrena, T.orqResFrenaVal(_limites.cuotaPct)),
    ];
    return ListView(
      key: const Key('orq-paso-3'),
      padding: const EdgeInsets.fromLTRB(20, 4, 20, 16),
      children: [
        PanelLimites(
          valor: _limites,
          alCambiar: (v) => setState(() => _limites = v),
          cuenta: cuenta?.etiqueta ?? _cuenta,
          ventanaPct: pct,
        ),
        const Rotulo(T.orqResumenTitulo),
        Container(
          padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 6),
          decoration: BoxDecoration(
            color: C.raised,
            borderRadius: BorderRadius.circular(12),
            border: Border.all(color: C.line),
          ),
          child: Column(
            children: [
              for (final (k, v) in filas)
                Padding(
                  padding: const EdgeInsets.symmetric(vertical: 8),
                  child: Row(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(k, style: tt.bodySmall),
                      const SizedBox(width: 12),
                      Expanded(
                        child: Text(
                          v,
                          textAlign: TextAlign.end,
                          style: tt.bodyMedium,
                        ),
                      ),
                    ],
                  ),
                ),
            ],
          ),
        ),
      ],
    );
  }

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    final titulos = [T.orqPaso1, T.orqPaso2, T.orqPaso3];
    final ultimo = _paso == 2;
    return PopScope(
      // El gesto de volver del sistema retrocede un paso, igual que la flecha.
      canPop: !_hayCambios || _creando,
      onPopInvokedWithResult: (salio, _) {
        if (!salio) _atras();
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
                      onPressed: _creando ? null : _atras,
                      icon: const Icon(Icons.arrow_back),
                      constraints: const BoxConstraints(
                        minWidth: 44,
                        minHeight: 44,
                      ),
                    ),
                    Expanded(
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Text(T.orqNuevo, style: tt.titleLarge),
                          Text(
                            T.orqPaso(_paso + 1, titulos[_paso]),
                            style: tt.bodySmall,
                          ),
                        ],
                      ),
                    ),
                  ],
                ),
              ),
              Padding(
                padding: const EdgeInsets.fromLTRB(20, 8, 20, 4),
                child: LinearProgressIndicator(
                  value: (_paso + 1) / 3,
                  minHeight: 4,
                  backgroundColor: C.line,
                  color: C.accent,
                ),
              ),
              Expanded(
                child: switch (_paso) {
                  0 => _paso1(tt),
                  1 => _paso2(tt),
                  _ => _paso3(tt),
                },
              ),
              Padding(
                padding: const EdgeInsets.fromLTRB(20, 8, 20, 12),
                child: Row(
                  children: [
                    Expanded(
                      child: OutlinedButton(
                        onPressed: _creando ? null : _atras,
                        child: Text(_paso == 0 ? T.cancelar : T.orqAtras),
                      ),
                    ),
                    const SizedBox(width: 10),
                    Expanded(
                      flex: 2,
                      child: FilledButton(
                        key: const Key('orq-siguiente'),
                        onPressed: !_puedeSeguir || _creando
                            ? null
                            : ultimo
                            ? _crear
                            : () => setState(() => _paso++),
                        child: Text(
                          ultimo
                              ? (_creando ? T.orqCreando : T.orqCrear)
                              : T.orqSiguiente,
                        ),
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

/// Una carpeta con su regla, en dos líneas: la ruta y un resumen de qué roles trabajan ahí. Un toque en el resumen abre la
/// hoja donde se elige cada rol y si edita o solo lee. Un rol puede editar en un repo y solo leer en otro.
class _TarjetaCarpeta extends StatelessWidget {
  const _TarjetaCarpeta({
    required this.carpeta,
    required this.roles,
    required this.alCambiar,
    required this.alQuitar,
  });

  final _Carpeta carpeta;
  final List<RolOrq> roles;
  final VoidCallback alCambiar;
  final VoidCallback alQuitar;

  String get _resumen {
    final l = [
      for (final r in roles)
        if (carpeta.acceso.containsKey(r.nombre))
          carpeta.acceso[r.nombre] == 'read' && r.modo != 'read'
              ? '${r.nombre} (${T.orqSoloLeeMin})'
              : r.nombre,
    ];
    return l.isEmpty ? T.orqSinRolesElegidos : l.join(', ');
  }

  Future<void> _elegir(BuildContext context) => showModalBottomSheet<void>(
    context: context,
    backgroundColor: C.surface,
    isScrollControlled: true,
    builder: (_) => _HojaRolesCarpeta(
      carpeta: carpeta,
      roles: roles,
      alCambiar: alCambiar,
    ),
  );

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    return Container(
      padding: const EdgeInsets.fromLTRB(14, 4, 4, 0),
      decoration: BoxDecoration(
        color: C.surface,
        borderRadius: BorderRadius.circular(14),
        border: Border.all(color: C.line),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              Expanded(
                child: Text(
                  ultimaCarpeta(carpeta.ruta),
                  style: tt.titleSmall,
                  overflow: TextOverflow.ellipsis,
                ),
              ),
              IconButton(
                tooltip: T.orqQuitarCarpeta,
                visualDensity: VisualDensity.compact,
                onPressed: alQuitar,
                icon: const Icon(Icons.close, size: 18),
              ),
            ],
          ),
          InkWell(
            key: Key('orq-roles-${carpeta.ruta}'),
            onTap: () => _elegir(context),
            child: Padding(
              padding: const EdgeInsets.fromLTRB(0, 0, 10, 12),
              child: Row(
                children: [
                  Expanded(
                    child: Text(
                      '${T.orqRolesEtiqueta}: $_resumen',
                      style: tt.bodySmall,
                      maxLines: 2,
                      overflow: TextOverflow.ellipsis,
                    ),
                  ),
                  const Icon(Icons.expand_more, size: 18),
                ],
              ),
            ),
          ),
        ],
      ),
    );
  }
}

/// Los roles de una carpeta: la casilla dice si trabaja ahí; el interruptor, si puede modificar archivos. Un rol que por
/// naturaleza solo lee (Planner, Revisor) no lleva interruptor.
class _HojaRolesCarpeta extends StatefulWidget {
  const _HojaRolesCarpeta({
    required this.carpeta,
    required this.roles,
    required this.alCambiar,
  });

  final _Carpeta carpeta;
  final List<RolOrq> roles;
  final VoidCallback alCambiar;

  @override
  State<_HojaRolesCarpeta> createState() => _HojaRolesCarpetaState();
}

class _HojaRolesCarpetaState extends State<_HojaRolesCarpeta> {
  _Carpeta get _c => widget.carpeta;

  void _cambiar(VoidCallback f) {
    setState(f);
    widget.alCambiar();
  }

  void _marcar(RolOrq r, bool entra) => _cambiar(() {
    if (entra) {
      _c.acceso[r.nombre] = r.modo == 'read' ? 'read' : 'edit';
    } else {
      _c.acceso.remove(r.nombre);
    }
  });

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    return SafeArea(
      child: ListView(
        shrinkWrap: true,
        padding: const EdgeInsets.fromLTRB(20, 16, 12, 16),
        children: [
          Text(ultimaCarpeta(_c.ruta), style: tt.titleMedium),
          Text(T.orqRolesQueEntran, style: tt.bodySmall),
          const SizedBox(height: 6),
          for (final r in widget.roles) _fila(tt, r),
        ],
      ),
    );
  }

  Widget _fila(TextTheme tt, RolOrq r) {
    final entra = _c.acceso.containsKey(r.nombre);
    final edita = _c.acceso[r.nombre] == 'edit';
    final soloLee = r.modo == 'read';
    return InkWell(
      onTap: () => _marcar(r, !entra),
      child: ConstrainedBox(
        constraints: const BoxConstraints(minHeight: 48),
        child: Row(
          children: [
            Checkbox(
              key: Key('orq-acceso-${_c.ruta}-${r.nombre}'),
              value: entra,
              onChanged: (v) => _marcar(r, v ?? false),
            ),
            Expanded(child: Text(r.nombre, style: tt.bodyMedium)),
            if (entra && !soloLee) ...[
              Text(edita ? T.orqEdita : T.orqSoloLee, style: tt.bodySmall),
              Switch(
                key: Key('orq-edita-${_c.ruta}-${r.nombre}'),
                value: edita,
                onChanged: (v) =>
                    _cambiar(() => _c.acceso[r.nombre] = v ? 'edit' : 'read'),
              ),
            ] else if (entra)
              Padding(
                padding: const EdgeInsets.only(right: 12),
                child: Text(T.orqSoloLee, style: tt.bodySmall),
              ),
          ],
        ),
      ),
    );
  }
}

/// Un rol en uso con lo que va a usar (modelo, pensamiento, pasos); un toque abre el ajuste solo para esta corrida.
class _FilaAjuste extends StatelessWidget {
  const _FilaAjuste({
    required this.rol,
    required this.ajuste,
    required this.alAjustar,
  });

  final RolOrq rol;
  final _Ajuste ajuste;
  final VoidCallback alAjustar;

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    final modelo = ajuste.modelo.isNotEmpty ? ajuste.modelo : rol.modelo;
    final esfuerzo = ajuste.esfuerzo.isNotEmpty
        ? ajuste.esfuerzo
        : rol.esfuerzo;
    final pasos = ajuste.pasos != 0 ? ajuste.pasos : rol.pasos;
    final linea = T.orqRolLinea(
      modeloCorto(modelo),
      nivelesDePensamiento[esfuerzo] ?? esfuerzo,
      pasos,
    );
    return InkWell(
      key: Key('orq-ajuste-${rol.nombre}'),
      onTap: alAjustar,
      child: ConstrainedBox(
        constraints: const BoxConstraints(minHeight: 56),
        child: Row(
          children: [
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                mainAxisAlignment: MainAxisAlignment.center,
                children: [
                  Text(rol.nombre, style: tt.bodyMedium),
                  Text(
                    [if (!ajuste.vacio) '*', linea].join(' ').trim(),
                    style: tt.bodySmall,
                  ),
                ],
              ),
            ),
            const Icon(Icons.chevron_right, size: 18),
          ],
        ),
      ),
    );
  }
}

/// Ajusta un rol solo para esta corrida: modelo, esfuerzo y pasos. Lo que se deja como está sigue siendo el valor del rol.
class _HojaRol extends StatefulWidget {
  const _HojaRol({
    required this.rol,
    required this.catalogo,
    required this.actual,
  });

  final RolOrq rol;
  final CatalogoModelos? catalogo;
  final _Ajuste actual;

  @override
  State<_HojaRol> createState() => _HojaRolState();
}

class _HojaRolState extends State<_HojaRol> {
  late String _modelo = widget.actual.modelo;
  late String _esfuerzo = widget.actual.esfuerzo;
  late int _pasos = widget.actual.pasos == 0
      ? widget.rol.pasos
      : widget.actual.pasos;

  static const _niveles = ['low', 'medium', 'high', 'xhigh', 'max'];

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    final c = widget.catalogo;
    final rol = widget.rol;
    final modeloEfectivo = _modelo.isNotEmpty ? _modelo : rol.modelo;
    final opcion = c?.efectivo(modeloEfectivo);
    final niveles = (opcion?.esfuerzos.isNotEmpty ?? false)
        ? opcion!.esfuerzos
        : _niveles;
    final pasosEsf = ['', ...niveles];
    final efectivoEsf = _esfuerzo.isNotEmpty ? _esfuerzo : rol.esfuerzo;
    final i = pasosEsf.indexOf(_esfuerzo).clamp(0, pasosEsf.length - 1);
    return SafeArea(
      child: Padding(
        padding: EdgeInsets.fromLTRB(
          20,
          16,
          20,
          12 + MediaQuery.viewInsetsOf(context).bottom,
        ),
        child: SingleChildScrollView(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text('${T.orqAjustarRol}: ${rol.nombre}', style: tt.titleMedium),
              const Rotulo(T.modelo),
              CampoElegible(
                titulo: _modelo.isEmpty
                    ? (rol.modelo.isEmpty
                          ? T.orqRolHereda
                          : modeloCorto(rol.modelo))
                    : (c?.efectivo(_modelo)?.etiqueta ?? modeloCorto(_modelo)),
                alTocar: c == null
                    ? null
                    : () async {
                        final v = await elegirDe(context, T.modelo, [
                          Opcion(
                            '',
                            rol.modelo.isEmpty
                                ? T.orqRolHereda
                                : modeloCorto(rol.modelo),
                          ),
                          for (final m in c.modelos)
                            Opcion(m.valor, m.etiqueta, detalle: m.descripcion),
                        ], _modelo);
                        if (v != null && mounted) setState(() => _modelo = v);
                      },
              ),
              const Rotulo(T.pensamiento),
              Text(
                _esfuerzo.isEmpty
                    ? (efectivoEsf.isEmpty
                          ? T.orqRolHereda
                          : (nivelesDePensamiento[efectivoEsf] ?? efectivoEsf))
                    : (nivelesDePensamiento[_esfuerzo] ?? _esfuerzo),
                style: tt.bodyMedium,
              ),
              Slider(
                value: i.toDouble(),
                min: 0,
                max: (pasosEsf.length - 1).toDouble(),
                divisions: pasosEsf.length - 1,
                onChanged: (v) =>
                    setState(() => _esfuerzo = pasosEsf[v.round()]),
              ),
              BarraValor(
                titulo: T.orqPasosMax,
                valor: _pasos == 0 ? 40 : _pasos,
                min: 5,
                max: 100,
                paso: 5,
                alCambiar: (v) => setState(() => _pasos = v),
              ),
              const SizedBox(height: 12),
              Row(
                children: [
                  Expanded(
                    child: OutlinedButton(
                      onPressed: () =>
                          Navigator.of(context).pop(const _Ajuste()),
                      child: const Text(T.orqRolHereda),
                    ),
                  ),
                  const SizedBox(width: 10),
                  Expanded(
                    flex: 2,
                    child: FilledButton(
                      onPressed: () => Navigator.of(context).pop(
                        _Ajuste(
                          modelo: _modelo,
                          esfuerzo: _esfuerzo,
                          pasos: _pasos == rol.pasos ? 0 : _pasos,
                        ),
                      ),
                      child: const Text(T.guardar),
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
