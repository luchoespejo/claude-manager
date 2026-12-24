import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import 'package:shared_preferences/shared_preferences.dart';

import '../api.dart';
import '../controlador.dart';
import '../enlaces.dart';
import '../idioma.dart';
import '../jira_foco.dart';
import '../modelos.dart';
import '../textos.dart';
import '../theme.dart';
import '../tiempo.dart';
import 'sprint.dart';

/// Pestaña Tarjetas: lo que la PC ya trajo de Jira, ordenado por lo que importa hoy y no por columna del tablero: lo que se
/// está trabajando, lo urgente, lo que espera prueba y lo que falta empezar. Cada sección se pliega; las dos últimas
/// arrancan cerradas y resumen por módulo. Desde acá no se escribe en Jira (eso pasa por una confirmación frente a la PC);
/// lo que sí se puede es abrir una sesión de Claude con la tarjeta, que no toca la tarjeta.
class Tarjetas extends StatefulWidget {
  const Tarjetas({
    super.key,
    required this.controlador,
    this.alAbrirSesion,
    this.api,
  });

  final Controlador controlador;

  /// Para pedir a la PC el contenido de la tarjeta al abrir su detalle. Sin esto, el detalle muestra solo lo de la lista.
  final Api? api;

  /// Abre el formulario de sesión con la tarjeta elegida (cuenta de Jira, tarjeta). Sin esto, el detalle no ofrece el botón.
  final void Function(String cuenta, TarjetaJira tarjeta)? alAbrirSesion;

  @override
  State<Tarjetas> createState() => _TarjetasState();
}

/// «cambió ayer», «cambió hace 3 días»: cuándo pasó la tarjeta a su estado actual. Las hechas no lo muestran.
String? _cambioDeEstado(TarjetaJira t) =>
    t.categoria != 'done' && t.cambioEstado > 0
    ? tr(
        'cambió ${hace(t.cambioEstado ~/ 1000)}',
        'changed ${hace(t.cambioEstado ~/ 1000)}',
      )
    : null;

class _TarjetasState extends State<Tarjetas> {
  /// Las secciones que la persona abrió o cerró a mano; el resto usa el valor de partida.
  final _abiertas = <String, bool>{};

  /// `foco` (la lista por lo que importa hoy) o `sprint` (el panel del sprint activo). Se recuerda entre aperturas.
  String _vista = 'foco';
  static const _claveVista = 'ui_tarjetas_vista';

  @override
  void initState() {
    super.initState();
    SharedPreferences.getInstance()
        .then((p) {
          final v = p.getString(_claveVista);
          if (mounted && v == 'sprint') {
            setState(() => _vista = v!);
          }
        })
        .catchError((_) {});
  }

  void _elegirVista(String v) {
    setState(() => _vista = v);
    SharedPreferences.getInstance()
        .then((p) => p.setString(_claveVista, v))
        .catchError((_) => false);
  }

  final _verTodas = <String>{};

  static const _filasVisibles = 4;

  // Se arma al dibujar: los colores siguen al tema y los textos al idioma, y los dos cambian con la app abierta.
  static Map<SeccionFoco, (String, Color, bool)> get _info => {
    SeccionFoco.trabajando: (T.jiraTrabajando, C.ok, true),
    SeccionFoco.prioridad: (T.jiraPrioridad, C.bad, true),
    SeccionFoco.probar: (T.jiraProbar, C.accent, false),
    SeccionFoco.porHacer: (T.jiraPorHacer, C.mute, false),
    SeccionFoco.hecho: (T.jiraHecho, C.ok, false),
  };

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: widget.controlador,
    builder: (context, _) {
      final tt = Theme.of(context).textTheme;
      final tableros = widget.controlador.tableros;
      return Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Padding(
            padding: const EdgeInsets.fromLTRB(16, 12, 16, 8),
            child: Text(T.tabTarjetas, style: tt.titleLarge),
          ),
          if (widget.api != null && tableros.isNotEmpty)
            Padding(
              padding: const EdgeInsets.fromLTRB(16, 0, 16, 8),
              child: SizedBox(
                width: double.infinity,
                child: SegmentedButton<String>(
                  key: const Key('tarjetas-vista'),
                  showSelectedIcon: false,
                  segments: [
                    ButtonSegment(value: 'foco', label: Text(T.tarjetasFoco)),
                    ButtonSegment(
                      value: 'sprint',
                      label: Text(T.tarjetasSprint),
                    ),
                  ],
                  selected: {_vista},
                  onSelectionChanged: (s) => _elegirVista(s.first),
                ),
              ),
            ),
          Expanded(
            child: _vista == 'sprint' &&
                      widget.api != null &&
                      tableros.isNotEmpty
                ? PanelSprint(api: widget.api!, tableros: tableros)
                : tableros.isEmpty
                ? Center(
                    child: Padding(
                      padding: const EdgeInsets.symmetric(horizontal: 32),
                      child: Column(
                        mainAxisSize: MainAxisSize.min,
                        children: [
                          Icon(
                            Icons.confirmation_number_outlined,
                            size: 40,
                            color: C.mute,
                          ),
                          const SizedBox(height: 12),
                          Text(T.jiraVacio, style: tt.titleMedium),
                          const SizedBox(height: 6),
                          Text(
                            T.jiraVacioDetalle,
                            textAlign: TextAlign.center,
                            style: tt.bodySmall,
                          ),
                        ],
                      ),
                    ),
                  )
                : RefreshIndicator(
                    onRefresh: widget.controlador.refrescar,
                    child: ListView(
                      // Siempre arrastrable: con pocas tarjetas la lista no llena la pantalla y, sin esto, no se podría tirar.
                      physics: const AlwaysScrollableScrollPhysics(),
                      padding: const EdgeInsets.fromLTRB(16, 0, 16, 24),
                      children: [
                        for (final t in tableros) ..._cuenta(context, t),
                        Padding(
                          padding: const EdgeInsets.only(top: 16),
                          child: Text(T.jiraSoloLectura, style: tt.bodySmall),
                        ),
                      ],
                    ),
                  ),
          ),
        ],
      );
    },
  );

  /// Qué pasa al tocar una tarjeta de este tablero: su detalle, con el botón de abrir sesión si la pantalla lo permite.
  void Function(TarjetaJira) _detalle(BuildContext context, TableroJira t) {
    final abrir = widget.alAbrirSesion;
    final api = widget.api;
    return (x) => hojaTarjeta(
      context,
      x,
      alAbrirSesion: abrir == null ? null : () => abrir(t.cuenta, x),
      cargar: api == null
          ? null
          : () async => DetalleJira.desde(
              await api.obtener(
                '/api/m/jira/issue?account=${Uri.encodeQueryComponent(t.cuenta)}&key=${Uri.encodeQueryComponent(x.clave)}',
              ) as Map<String, dynamic>,
            ),
    );
  }

  List<Widget> _cuenta(BuildContext context, TableroJira t) {
    final tt = Theme.of(context).textTheme;
    final grupos = agruparFoco(t.tarjetas);
    return [
      Padding(
        padding: const EdgeInsets.fromLTRB(2, 12, 2, 8),
        child: Text(t.nombre, style: tt.titleMedium),
      ),
      if (t.traidoAl == 0 || t.tarjetas.isEmpty)
        Padding(
          padding: const EdgeInsets.symmetric(vertical: 8),
          child: Text(T.jiraSinTarjetas, style: tt.bodySmall),
        ),
      for (final s in SeccionFoco.values)
        if (grupos[s]!.isNotEmpty) _seccion(context, t, s, grupos[s]!),
    ];
  }

  Widget _seccion(
    BuildContext context,
    TableroJira t,
    SeccionFoco s,
    List<TarjetaJira> lista,
  ) {
    final (titulo, color, abierta) = _info[s]!;
    final clave = '${t.cuenta}:${s.name}';
    final tt = Theme.of(context).textTheme;
    final porModulos = s == SeccionFoco.probar || s == SeccionFoco.porHacer;
    final modulos = porModulos ? porModulo(lista) : const [];
    final limite = s == SeccionFoco.prioridad && !_verTodas.contains(clave)
        ? _filasVisibles
        : lista.length;
    return Padding(
      padding: const EdgeInsets.only(bottom: 12),
      child: Material(
        color: C.surface,
        clipBehavior: Clip.antiAlias,
        shape: RoundedRectangleBorder(
          side: BorderSide(color: C.line),
          borderRadius: BorderRadius.circular(14),
        ),
        child: Theme(
          data: Theme.of(context).copyWith(dividerColor: Colors.transparent),
          child: ExpansionTile(
            key: PageStorageKey<String>(clave),
            initiallyExpanded: _abiertas[clave] ?? abierta,
            onExpansionChanged: (v) => _abiertas[clave] = v,
            tilePadding: const EdgeInsets.symmetric(horizontal: 16),
            childrenPadding: EdgeInsets.zero,
            title: Row(
              children: [
                Container(
                  width: 4,
                  height: 22,
                  decoration: BoxDecoration(
                    color: color,
                    borderRadius: BorderRadius.circular(2),
                  ),
                ),
                const SizedBox(width: 12),
                Flexible(child: Text(titulo, style: tt.titleSmall)),
                const SizedBox(width: 10),
                _Contador(lista.length),
              ],
            ),
            subtitle: modulos.isEmpty
                ? null
                : Padding(
                    padding: const EdgeInsets.only(top: 8, left: 16),
                    child: Wrap(
                      spacing: 6,
                      runSpacing: 6,
                      children: [
                        for (final m in modulos.take(4))
                          _Modulo(
                            m.key,
                            m.value.length,
                            m.value.any((x) => prioridadJira(x) == 0),
                          ),
                      ],
                    ),
                  ),
            children: [
              if (porModulos)
                for (final m in modulos)
                  _ModuloAbierto(
                    nombre: m.key,
                    tarjetas: m.value,
                    color: color,
                    alTocar: _detalle(context, t),
                  )
              else ...[
                for (final x in lista.take(limite))
                  _Fila(
                    tarjeta: x,
                    color: color,
                    alTocar: _detalle(context, t),
                  ),
                if (lista.length > limite)
                  InkWell(
                    onTap: () => setState(() => _verTodas.add(clave)),
                    child: Container(
                      height: 48,
                      alignment: Alignment.centerLeft,
                      padding: const EdgeInsets.symmetric(horizontal: 16),
                      decoration: BoxDecoration(
                        border: Border(top: BorderSide(color: C.line)),
                      ),
                      child: Text(
                        T.jiraVerMas(lista.length - limite),
                        style: tt.labelLarge?.copyWith(color: C.accent),
                      ),
                    ),
                  ),
              ],
            ],
          ),
        ),
      ),
    );
  }
}

class _Contador extends StatelessWidget {
  const _Contador(this.n);

  final int n;

  @override
  Widget build(BuildContext context) => Container(
    padding: const EdgeInsets.symmetric(horizontal: 8),
    constraints: const BoxConstraints(minWidth: 26),
    height: 22,
    alignment: Alignment.center,
    decoration: BoxDecoration(
      color: C.raised,
      borderRadius: BorderRadius.circular(11),
    ),
    child: Text('$n', style: Theme.of(context).textTheme.labelMedium),
  );
}

class _Modulo extends StatelessWidget {
  const _Modulo(this.nombre, this.n, this.urgente);

  final String nombre;
  final int n;
  final bool urgente;

  @override
  Widget build(BuildContext context) => Container(
    padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 3),
    decoration: BoxDecoration(
      border: Border.all(color: urgente ? C.bad : C.line),
      borderRadius: BorderRadius.circular(14),
    ),
    child: Text(
      '$nombre $n',
      style: Theme.of(context).textTheme.labelMedium?.copyWith(
        color: urgente ? C.bad : C.mute,
        fontWeight: FontWeight.w600,
      ),
    ),
  );
}

/// Un módulo dentro de «Para probar» o «Por hacer»: cerrado muestra solo cuántas hay; abierto, sus tarjetas.
class _ModuloAbierto extends StatelessWidget {
  const _ModuloAbierto({
    required this.nombre,
    required this.tarjetas,
    required this.color,
    required this.alTocar,
  });

  final String nombre;
  final List<TarjetaJira> tarjetas;
  final Color color;
  final void Function(TarjetaJira) alTocar;

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    return Theme(
      data: Theme.of(context).copyWith(dividerColor: Colors.transparent),
      child: ExpansionTile(
        key: PageStorageKey<String>('m:$nombre:${tarjetas.first.clave}'),
        tilePadding: const EdgeInsets.symmetric(horizontal: 16),
        childrenPadding: EdgeInsets.zero,
        collapsedBackgroundColor: C.bg,
        backgroundColor: C.bg,
        title: Row(
          children: [
            Text(
              nombre,
              style: tt.labelLarge?.copyWith(fontWeight: FontWeight.w700),
            ),
            const SizedBox(width: 10),
            Text('${tarjetas.length}', style: tt.bodySmall),
          ],
        ),
        children: [
          for (final x in tarjetas)
            _Fila(tarjeta: x, color: color, alTocar: alTocar),
        ],
      ),
    );
  }
}

class _Fila extends StatelessWidget {
  const _Fila({
    required this.tarjeta,
    required this.color,
    required this.alTocar,
  });

  final TarjetaJira tarjeta;
  final Color color;
  final void Function(TarjetaJira) alTocar;

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    final urgente = prioridadJira(tarjeta) <= 1;
    return InkWell(
      onTap: () => alTocar(tarjeta),
      child: Container(
        constraints: const BoxConstraints(minHeight: 56),
        padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 10),
        decoration: BoxDecoration(
          border: Border(top: BorderSide(color: C.line)),
        ),
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            SizedBox(
              width: 62,
              child: Text(
                tarjeta.clave,
                style: tt.bodySmall?.copyWith(
                  color: color,
                  fontWeight: FontWeight.w700,
                ),
              ),
            ),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    tarjeta.titulo,
                    maxLines: 2,
                    overflow: TextOverflow.ellipsis,
                  ),
                  const SizedBox(height: 2),
                  Text(
                    [
                      urgente
                          ? '${tarjeta.estado} · ▲ ${tarjeta.prioridad}'
                          : tarjeta.estado,
                      ?_cambioDeEstado(tarjeta),
                    ].join(' · '),
                    style: tt.bodySmall?.copyWith(
                      color: urgente ? C.bad : null,
                    ),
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

/// El contenido de una tarjeta tal como lo trae la PC: lo que no está en la lista (descripción, persona asignada, etiquetas).
class DetalleJira {
  const DetalleJira({
    required this.descripcion,
    required this.asignada,
    required this.etiquetas,
  });

  final String descripcion;
  final String asignada;
  final List<String> etiquetas;

  factory DetalleJira.desde(Map<String, dynamic> j) => DetalleJira(
    descripcion: j['description'] as String? ?? '',
    asignada: j['assignee'] as String? ?? '',
    etiquetas: [for (final e in (j['labels'] as List? ?? const [])) '$e'],
  );
}

/// El detalle de una tarjeta, con el atajo a abrirla en Jira y, si se pasa `alAbrirSesion`, el de abrir una sesión con ella.
/// Con `cargar` muestra además la descripción, que se pide a la PC al abrir la hoja. Nada de esto escribe en Jira.
Future<void> hojaTarjeta(
  BuildContext context,
  TarjetaJira t, {
  VoidCallback? alAbrirSesion,
  Future<DetalleJira> Function()? cargar,
}) => showModalBottomSheet<void>(
  context: context,
  backgroundColor: C.surface,
  isScrollControlled: true,
  constraints: BoxConstraints(
    maxHeight: MediaQuery.of(context).size.height * 0.88,
  ),
  builder: (c) => _HojaTarjeta(
    tarjeta: t,
    alAbrirSesion: alAbrirSesion,
    cargar: cargar,
    // La hoja de enlace se abre sobre la pantalla, no sobre la hoja que se cierra.
    alAbrirEnlace: () {
      Navigator.pop(c);
      mostrarHojaEnlace(context, t.url);
    },
    alAbrirSesionYCerrar: alAbrirSesion == null
        ? null
        : () {
            Navigator.pop(c);
            alAbrirSesion();
          },
  ),
);

class _HojaTarjeta extends StatefulWidget {
  const _HojaTarjeta({
    required this.tarjeta,
    required this.alAbrirSesion,
    required this.cargar,
    required this.alAbrirEnlace,
    required this.alAbrirSesionYCerrar,
  });

  final TarjetaJira tarjeta;
  final VoidCallback? alAbrirSesion;
  final Future<DetalleJira> Function()? cargar;
  final VoidCallback alAbrirEnlace;
  final VoidCallback? alAbrirSesionYCerrar;

  @override
  State<_HojaTarjeta> createState() => _HojaTarjetaState();
}

class _HojaTarjetaState extends State<_HojaTarjeta> {
  DetalleJira? _detalle;
  bool _fallo = false;

  @override
  void initState() {
    super.initState();
    _traer();
  }

  Future<void> _traer() async {
    final cargar = widget.cargar;
    if (cargar == null) return;
    setState(() => _fallo = false);
    try {
      final d = await cargar();
      if (mounted) setState(() => _detalle = d);
    } catch (_) {
      if (mounted) setState(() => _fallo = true);
    }
  }

  Widget _contenido(TextTheme tt) {
    if (widget.cargar == null) return const SizedBox.shrink();
    if (_fallo) {
      return Padding(
        padding: const EdgeInsets.only(top: 14),
        child: Row(
          children: [
            Expanded(child: Text(T.jiraDetalleFallo, style: tt.bodySmall)),
            TextButton(onPressed: _traer, child: Text(T.reintentar)),
          ],
        ),
      );
    }
    final d = _detalle;
    if (d == null) {
      return const Padding(
        padding: EdgeInsets.only(top: 18),
        child: Center(
          child: SizedBox(
            width: 22,
            height: 22,
            child: CircularProgressIndicator(strokeWidth: 2),
          ),
        ),
      );
    }
    final datos = [
      if (d.asignada.isNotEmpty) '${T.jiraAsignada}: ${d.asignada}',
      if (d.etiquetas.isNotEmpty) d.etiquetas.join(', '),
    ];
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        if (datos.isNotEmpty) ...[
          const SizedBox(height: 6),
          Text(datos.join(' · '), style: tt.bodySmall),
        ],
        const SizedBox(height: 14),
        Row(
          children: [
            Expanded(child: Text(T.jiraDescripcion, style: tt.labelMedium)),
            // Para mandar la descripción por mensaje sin seleccionar párrafo por párrafo.
            if (d.descripcion.isNotEmpty)
              IconButton(
                key: const Key('tarjeta-copiar'),
                tooltip: T.copiarDescripcion,
                visualDensity: VisualDensity.compact,
                onPressed: () async {
                  final mensajes = ScaffoldMessenger.of(context);
                  await Clipboard.setData(ClipboardData(text: d.descripcion));
                  mensajes.showSnackBar(
                    SnackBar(content: Text(T.archivoCopiado)),
                  );
                },
                icon: const Icon(Icons.copy_outlined, size: 18),
              ),
          ],
        ),
        const SizedBox(height: 6),
        SelectableText(
          d.descripcion.isEmpty ? T.jiraSinDescripcion : d.descripcion,
          key: const Key('tarjeta-descripcion'),
          style: tt.bodyMedium?.copyWith(
            color: d.descripcion.isEmpty ? C.mute : null,
            height: 1.5,
          ),
        ),
      ],
    );
  }

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    final t = widget.tarjeta;
    return SafeArea(
      child: Padding(
        padding: const EdgeInsets.all(16),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(t.clave, style: tt.labelMedium),
            const SizedBox(height: 4),
            Text(t.titulo, style: tt.titleMedium),
            const SizedBox(height: 10),
            Text(
              [
                t.estado,
                ?_cambioDeEstado(t),
                t.prioridad,
                t.tipo,
                t.proyecto,
              ].where((x) => x.isNotEmpty).join(' · '),
              style: tt.bodySmall,
            ),
            // La descripción puede ser larga: scrollea ella sola y los botones quedan siempre a la vista.
            Flexible(child: SingleChildScrollView(child: _contenido(tt))),
            const SizedBox(height: 14),
            Row(
              children: [
                Expanded(
                  child: OutlinedButton(
                    onPressed: esEnlaceSeguro(t.url)
                        ? widget.alAbrirEnlace
                        : null,
                    child: Text(T.jiraAbrir),
                  ),
                ),
                if (widget.alAbrirSesionYCerrar != null) ...[
                  const SizedBox(width: 10),
                  Expanded(
                    flex: 2,
                    child: FilledButton(
                      key: const Key('tarjeta-abrir-sesion'),
                      onPressed: widget.alAbrirSesionYCerrar,
                      child: Text(T.jiraAbrirSesion),
                    ),
                  ),
                ],
              ],
            ),
          ],
        ),
      ),
    );
  }
}
