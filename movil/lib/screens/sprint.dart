import 'dart:math' as math;

import 'package:flutter/material.dart';
import 'package:shared_preferences/shared_preferences.dart';

import '../api.dart';
import '../idioma.dart';
import '../modelos.dart';
import '../sprint_jira.dart';
import '../textos.dart';
import '../theme.dart';
import '../tiempo.dart';

const _meses = [
  'ene', 'feb', 'mar', 'abr', 'may', 'jun',
  'jul', 'ago', 'sep', 'oct', 'nov', 'dic', //
];
const _mesesEn = [
  'Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun',
  'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec', //
];

String _fecha(int ms) {
  final d = DateTime.fromMillisecondsSinceEpoch(ms);
  return tr(
    '${d.day} ${_meses[d.month - 1]}',
    '${_mesesEn[d.month - 1]} ${d.day}',
  );
}

String _dec(double n) =>
    (n * 10).round() % 10 == 0 ? '${n.round()}' : decimal(n);

String _dias(int n) =>
    tr('$n ${n == 1 ? 'día' : 'días'}', '$n ${n == 1 ? 'day' : 'days'}');

/// La vista «Sprint» de la pestaña Tarjetas: tres miradas del mismo sprint activo (panorama, ritmo y equipo). La PC arma los
/// números; acá solo se leen y se dibujan.
class PanelSprint extends StatefulWidget {
  const PanelSprint({super.key, required this.api, required this.tableros});

  final Api api;
  final List<TableroJira> tableros;

  @override
  State<PanelSprint> createState() => _PanelSprintState();
}

class _Carga {
  List<SprintVista>? vistas;
  String? error;
}

class _PanelSprintState extends State<PanelSprint> {
  static const _claveModo = 'ui_sprint_modo';
  static const _claveSubs = 'ui_sprint_subtareas';

  String _modo = 'pan';
  // Apagado de partida: contar subtareas es una decisión de quien mira el sprint, no algo que se le imponga.
  bool _subtareas = false;
  final _datos = <String, _Carga>{};

  @override
  void initState() {
    super.initState();
    _leerPreferencias().then((_) => _cargar());
  }

  Future<void> _leerPreferencias() async {
    try {
      final p = await SharedPreferences.getInstance();
      final m = p.getString(_claveModo);
      if (mounted) {
        setState(() {
          if (const ['pan', 'rit', 'eq'].contains(m)) _modo = m!;
          _subtareas = p.getBool(_claveSubs) ?? false;
        });
      }
    } catch (_) {
      // sin preferencias se usan las de partida
    }
  }

  Future<void> _guardar() async {
    try {
      final p = await SharedPreferences.getInstance();
      await p.setString(_claveModo, _modo);
      await p.setBool(_claveSubs, _subtareas);
    } catch (_) {
      // no es grave: se pierde la elección al cerrar la app
    }
  }

  /// Pide el sprint de todas las cuentas a la vez: una cuenta lenta o caída no demora a las demás, y cada una aparece
  /// apenas llega.
  Future<void> _cargar() =>
      Future.wait([for (final t in widget.tableros) _cargarCuenta(t)]);

  Future<void> _cargarCuenta(TableroJira t) async {
    final c = _datos.putIfAbsent(t.cuenta, _Carga.new);
    try {
      final j = await widget.api.obtener(
        '/api/m/jira/sprints?account=${Uri.encodeQueryComponent(t.cuenta)}&subtasks=${_subtareas ? 1 : 0}',
      ) as List;
      c
        ..vistas = [
          for (final x in j)
            if (x is Map) SprintVista.desde(x.cast<String, dynamic>()),
        ]
        ..error = null;
    } on ApiError catch (e) {
      c.error = e.message.isEmpty ? T.sprintFallo : e.message;
    } catch (_) {
      c.error = T.sprintFallo;
    }
    if (mounted) setState(() {});
  }

  void _elegirModo(String m) {
    setState(() => _modo = m);
    _guardar();
  }

  void _cambiarSubtareas(bool v) {
    setState(() {
      _subtareas = v;
      for (final c in _datos.values) {
        c.vistas = null;
      }
    });
    _guardar();
    _cargar();
  }

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    return RefreshIndicator(
      onRefresh: _cargar,
      child: ListView(
        physics: const AlwaysScrollableScrollPhysics(),
        padding: const EdgeInsets.fromLTRB(16, 0, 16, 24),
        children: [
          SizedBox(
            width: double.infinity,
            child: SegmentedButton<String>(
              key: const Key('sprint-modo'),
              showSelectedIcon: false,
              segments: [
                ButtonSegment(value: 'pan', label: Text(T.sprintPanorama)),
                ButtonSegment(value: 'rit', label: Text(T.sprintRitmo)),
                ButtonSegment(value: 'eq', label: Text(T.sprintEquipo)),
              ],
              selected: {_modo},
              onSelectionChanged: (s) => _elegirModo(s.first),
            ),
          ),
          SwitchListTile(
            key: const Key('sprint-subtareas'),
            contentPadding: EdgeInsets.zero,
            title: Text(T.sprintSubtareas),
            subtitle: Text(T.sprintSubtareasNota, style: tt.bodySmall),
            value: _subtareas,
            onChanged: _cambiarSubtareas,
          ),
          for (final t in widget.tableros) ..._cuenta(t, tt),
        ],
      ),
    );
  }

  List<Widget> _cuenta(TableroJira t, TextTheme tt) {
    final c = _datos[t.cuenta];
    return [
      if (widget.tableros.length > 1)
        Padding(
          padding: const EdgeInsets.fromLTRB(2, 12, 2, 8),
          child: Text(t.nombre, style: tt.titleMedium),
        ),
      if (c == null || (c.vistas == null && c.error == null))
        const Padding(
          padding: EdgeInsets.symmetric(vertical: 32),
          child: Center(child: CircularProgressIndicator(strokeWidth: 2)),
        )
      else if (c.error != null)
        Padding(
          padding: const EdgeInsets.symmetric(vertical: 16),
          child: Row(
            children: [
              Expanded(child: Text(c.error!, style: tt.bodySmall)),
              TextButton(
                onPressed: () {
                  c.error = null;
                  setState(() {});
                  _cargarCuenta(t);
                },
                child: Text(T.reintentar),
              ),
            ],
          ),
        )
      else if (c.vistas!.isEmpty)
        Padding(
          padding: const EdgeInsets.symmetric(vertical: 32),
          child: Column(
            children: [
              Icon(Icons.event_busy_outlined, size: 40, color: C.mute),
              const SizedBox(height: 12),
              Text(T.sprintSinActivoTitulo, style: tt.titleMedium),
              const SizedBox(height: 6),
              Text(
                T.sprintSinActivo,
                textAlign: TextAlign.center,
                style: tt.bodySmall,
              ),
            ],
          ),
        )
      else
        for (final v in c.vistas!) ..._vista(v),
    ];
  }

  List<Widget> _vista(SprintVista v) => [
    _Cabecera(v),
    const SizedBox(height: 12),
    ...switch (_modo) {
      'rit' => _ritmo(v),
      'eq' => _equipo(v),
      _ => _panorama(v),
    },
  ];
}

// ------------------------------------------------------------------ piezas comunes

class _Caja extends StatelessWidget {
  const _Caja({this.titulo, required this.child, this.aviso = false});

  final String? titulo;
  final Widget child;
  final bool aviso;

  @override
  Widget build(BuildContext context) => Container(
    width: double.infinity,
    margin: const EdgeInsets.only(bottom: 12),
    padding: const EdgeInsets.all(16),
    decoration: BoxDecoration(
      color: C.surface,
      borderRadius: BorderRadius.circular(14),
      border: Border.all(color: aviso ? C.warn : C.line),
    ),
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        if (titulo != null) ...[
          Text(
            titulo!.toUpperCase(),
            style: TextStyle(
              color: C.mute,
              fontSize: 11,
              fontWeight: FontWeight.w700,
              letterSpacing: 0.6,
            ),
          ),
          const SizedBox(height: 12),
        ],
        child,
      ],
    ),
  );
}

class _Cabecera extends StatelessWidget {
  const _Cabecera(this.v);

  final SprintVista v;

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    final vencido = v.vencidoHace > 0;
    final estado = vencido
        ? T.sprintVencio(_dias(v.vencidoHace))
        : (v.tieneFechas
              ? (v.quedan == 0
                    ? T.sprintTerminaHoy
                    : T.sprintQuedan(_dias(v.quedan)))
              : '');
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Row(
          children: [
            Flexible(child: Text(v.nombre, style: tt.titleLarge)),
            if (estado.isNotEmpty) ...[
              const SizedBox(width: 10),
              Container(
                padding: const EdgeInsets.symmetric(
                  horizontal: 10,
                  vertical: 3,
                ),
                decoration: BoxDecoration(
                  border: Border.all(color: vencido ? C.warn : C.ok),
                  borderRadius: BorderRadius.circular(12),
                ),
                child: Text(
                  estado,
                  style: TextStyle(
                    color: vencido ? C.warn : C.ok,
                    fontSize: 12,
                    fontWeight: FontWeight.w600,
                  ),
                ),
              ),
            ],
          ],
        ),
        const SizedBox(height: 4),
        Text(
          [
            if (v.tieneFechas)
              '${_fecha(v.inicio)} → ${_fecha(v.fin)} · ${_dias(v.duracion)}',
            v.conSubtareas
                ? T.sprintActividades(v.total)
                : T.sprintTarjetas(v.total),
          ].join(' · '),
          style: tt.bodySmall,
        ),
      ],
    );
  }
}

class _Barra extends StatelessWidget {
  const _Barra({required this.pct, required this.color});

  final int pct;
  final Color color;

  @override
  Widget build(BuildContext context) => ClipRRect(
    borderRadius: BorderRadius.circular(7),
    child: Stack(
      children: [
        Container(height: 14, color: C.raised),
        FractionallySizedBox(
          widthFactor: pct.clamp(0, 100) / 100,
          child: Container(height: 14, color: color),
        ),
      ],
    ),
  );
}

class _Dato extends StatelessWidget {
  const _Dato(this.titulo, this.grande, this.nota, {this.unidad, this.aviso});

  final String titulo;
  final String grande;
  final String nota;
  final String? unidad;
  final bool? aviso;

  @override
  Widget build(BuildContext context) => _Caja(
    titulo: titulo,
    aviso: aviso ?? false,
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text.rich(
          TextSpan(
            text: grande,
            style: const TextStyle(fontSize: 32, fontWeight: FontWeight.w700),
            children: [
              if (unidad != null)
                TextSpan(
                  text: ' $unidad',
                  style: TextStyle(
                    fontSize: 13,
                    fontWeight: FontWeight.w400,
                    color: C.mute,
                  ),
                ),
            ],
          ),
        ),
        const SizedBox(height: 6),
        Text(nota, style: Theme.of(context).textTheme.bodySmall),
      ],
    ),
  );
}

/// Dos datos lado a lado: en 390 px entran justos y se ven de un vistazo.
Widget _par(Widget a, Widget b) => IntrinsicHeight(
  child: Row(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      Expanded(child: a),
      const SizedBox(width: 12),
      Expanded(child: b),
    ],
  ),
);

class _Leyenda extends StatelessWidget {
  const _Leyenda();

  @override
  Widget build(BuildContext context) => Wrap(
    spacing: 16,
    runSpacing: 6,
    children: [
      for (final (c, t) in [
        (C.ok, T.sprintHecho),
        (C.accent, T.sprintEnCurso),
        (C.mute, T.sprintPorHacer),
      ])
        Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            Container(
              width: 11,
              height: 11,
              decoration: BoxDecoration(
                color: c,
                borderRadius: BorderRadius.circular(3),
              ),
            ),
            const SizedBox(width: 6),
            Text(t, style: Theme.of(context).textTheme.bodySmall),
          ],
        ),
    ],
  );
}

/// Barra apilada Hecho · En curso · Por hacer; `ancho` es la fracción (0 a 1) del largo máximo que ocupa.
class _Apilada extends StatelessWidget {
  const _Apilada({
    required this.g,
    this.alto = 28,
    this.ancho = 1,
    this.rotulos = false,
  });

  final GrupoSprint g;
  final double alto;
  final double ancho;
  final bool rotulos;

  @override
  Widget build(BuildContext context) {
    Widget seg(int n, Color c, String t) => n == 0
        ? const SizedBox.shrink()
        : Expanded(
            flex: n,
            child: Container(
              height: alto,
              margin: const EdgeInsets.only(right: 2),
              alignment: rotulos ? Alignment.centerLeft : Alignment.center,
              padding: EdgeInsets.symmetric(horizontal: rotulos ? 10 : 2),
              decoration: BoxDecoration(
                color: c,
                borderRadius: BorderRadius.circular(5),
              ),
              child: Text(
                rotulos ? '$t · $n' : '$n',
                maxLines: 1,
                overflow: TextOverflow.clip,
                style: TextStyle(
                  color: C.bg,
                  fontSize: 12,
                  fontWeight: FontWeight.w700,
                ),
              ),
            ),
          );
    return FractionallySizedBox(
      alignment: Alignment.centerLeft,
      widthFactor: ancho.clamp(0.05, 1),
      child: Row(
        children: [
          seg(g.hechas, C.ok, T.sprintHecho),
          seg(g.enCurso, C.accent, T.sprintEnCurso),
          seg(g.porHacer, C.mute, T.sprintPorHacer),
        ],
      ),
    );
  }
}

// ------------------------------------------------------------------ A · Panorama

List<Widget> _panorama(SprintVista v) {
  final todo = GrupoSprint(
    nombre: '',
    porHacer: v.porHacer,
    enCurso: v.enCurso,
    hechas: v.hechas,
  );
  String pct(int n) => v.total == 0
      ? tr('0 %', '0%')
      : tr(
          '${(100 * n / v.total).round()} %',
          '${(100 * n / v.total).round()}%',
        );
  return [
    _Caja(
      titulo: T.sprintTiempoTrabajo,
      aviso: v.atrasado,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          if (v.tieneFechas) ...[
            _Fila2(
              T.sprintTiempoPasado,
              v.vencidoHace > 0
                  ? T.sprintPlazoCumplido
                  : T.sprintDeDias(v.transcurridos, v.duracion, v.pctTiempo),
            ),
            const SizedBox(height: 6),
            _Barra(pct: v.pctTiempo, color: const Color(0xFFAAB3C9)),
            const SizedBox(height: 16),
          ],
          _Fila2(
            T.sprintTrabajoCerrado,
            tr(
              '${v.hechas} de ${v.total} · ${v.pctTrabajo} %',
              '${v.hechas} of ${v.total} · ${v.pctTrabajo}%',
            ),
          ),
          const SizedBox(height: 6),
          _Barra(pct: v.pctTrabajo, color: C.ok),
          const SizedBox(height: 14),
          Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              if (v.atrasado)
                Padding(
                  padding: EdgeInsets.only(right: 8, top: 1),
                  child: Icon(
                    Icons.warning_amber_rounded,
                    size: 18,
                    color: C.warn,
                  ),
                ),
              Expanded(child: Text(v.mensaje)),
            ],
          ),
        ],
      ),
    ),
    _Caja(
      titulo: T.sprintEstadoDe(v.total),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          _Apilada(g: todo, alto: 44, rotulos: true),
          const SizedBox(height: 12),
          Wrap(
            spacing: 14,
            runSpacing: 4,
            children: [
              for (final t in [
                T.sprintPctHecho(pct(v.hechas)),
                T.sprintPctEnCurso(pct(v.enCurso)),
                T.sprintPctSinEmpezar(pct(v.porHacer)),
                if (v.canceladas > 0) T.sprintCanceladas(v.canceladas),
              ])
                Text(t, style: TextStyle(color: C.mute, fontSize: 12)),
            ],
          ),
        ],
      ),
    ),
    _par(
      _Dato(
        T.sprintCerradasSemana,
        '${v.cerradasSemana}',
        v.cerradasSemana > v.cerradasAntes
            ? T.sprintMasQue(v.cerradasSemana - v.cerradasAntes)
            : v.cerradasSemana < v.cerradasAntes
            ? T.sprintMenosQue(v.cerradasAntes - v.cerradasSemana)
            : T.sprintIgualQue,
      ),
      _Dato(
        T.sprintSinAsignar,
        '${v.sinAsignar}',
        v.sinAsignar > 0 ? T.sprintNadieTomo : T.sprintTodasDueno,
      ),
    ),
    if (v.conPuntos > 0)
      _Dato(
        T.sprintPuntos,
        _dec(v.puntosHechos),
        T.sprintConEstimacion(v.conPuntos, v.total),
        unidad: 'de ${_dec(v.puntos)}',
      ),
    if (v.objetivo.isNotEmpty)
      _Caja(titulo: T.sprintObjetivo, child: Text(v.objetivo)),
    _Caja(
      titulo: T.sprintParaMirar,
      child: v.mirar.isEmpty
          ? Text(T.sprintNadaParado, style: TextStyle(color: C.mute))
          : Column(
              children: [
                for (final m in v.mirar)
                  Container(
                    constraints: const BoxConstraints(minHeight: 52),
                    padding: const EdgeInsets.symmetric(vertical: 8),
                    decoration: BoxDecoration(
                      border: Border(top: BorderSide(color: C.line)),
                    ),
                    child: Row(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        SizedBox(
                          width: 62,
                          child: Text(
                            m.clave,
                            style: TextStyle(
                              color: C.accent,
                              fontWeight: FontWeight.w700,
                              fontSize: 12,
                            ),
                          ),
                        ),
                        Expanded(
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [
                              Text(
                                m.titulo,
                                maxLines: 2,
                                overflow: TextOverflow.ellipsis,
                              ),
                              const SizedBox(height: 2),
                              Text(
                                m.quieta
                                    ? T.sprintQuietaHace(m.estado, m.dias)
                                    : T.sprintSinAsignarMin,
                                style: TextStyle(color: C.mute, fontSize: 12),
                              ),
                            ],
                          ),
                        ),
                      ],
                    ),
                  ),
              ],
            ),
    ),
  ];
}

class _Fila2 extends StatelessWidget {
  const _Fila2(this.izq, this.der);

  final String izq;
  final String der;

  @override
  Widget build(BuildContext context) => Row(
    mainAxisAlignment: MainAxisAlignment.spaceBetween,
    children: [
      Flexible(child: Text(izq)),
      const SizedBox(width: 8),
      Text(der, style: const TextStyle(fontWeight: FontWeight.w700)),
    ],
  );
}

// ------------------------------------------------------------------ B · Ritmo

List<Widget> _ritmo(SprintVista v) {
  if (!v.tieneFechas || v.dias.isEmpty) {
    return [
      _Caja(
        child: Text(T.sprintSinFechas, style: TextStyle(color: C.mute)),
      ),
    ];
  }
  final idx = v.dias.length - 1;
  final necesario = v.ritmoNecesario;
  return [
    _par(
      _Dato(T.sprintSinCerrar, '${v.restantes}', 'de ${v.total}'),
      _Dato(
        T.sprintRitmoHoy,
        _dec(v.ritmo),
        T.sprintCerradasEn(v.hechas, idx),
        unidad: T.porDia,
      ),
    ),
    _par(
      _Dato(
        T.sprintRitmoNecesario,
        necesario == null ? '—' : _dec(necesario),
        necesario == null
            ? T.sprintPlazoPaso
            : T.sprintEnDias(v.restantes, v.quedan),
        unidad: necesario == null ? null : T.porDia,
      ),
      v.vencidoHace > 0
          ? _Dato(T.sprintQuedanTitulo, '${v.restantes}', T.sprintPasadoPlazo)
          : _Dato(
              T.sprintAEsteRitmo,
              '~${v.proyectadas}',
              T.sprintAlCierre(_fecha(v.fin)),
              unidad: T.sprintSinCerrarMin,
              aviso: v.proyectadas > 0,
            ),
    ),
    _Caja(
      titulo: T.sprintBurndown,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          AspectRatio(
            aspectRatio: 1.35,
            child: CustomPaint(
              key: const Key('sprint-burndown'),
              painter: _Burndown(v),
            ),
          ),
          const SizedBox(height: 10),
          Wrap(
            spacing: 16,
            runSpacing: 6,
            children: [
              for (final (c, t) in [
                (C.accent, T.sprintReal),
                (C.mute, T.sprintIdeal),
                if (v.vencidoHace == 0) (C.warn, T.sprintProyeccion),
              ])
                Row(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    Container(width: 16, height: 3, color: c),
                    const SizedBox(width: 6),
                    Text(t, style: TextStyle(color: C.mute, fontSize: 12)),
                  ],
                ),
            ],
          ),
          const SizedBox(height: 8),
          Text(
            T.sprintBurndownNota,
            style: TextStyle(color: C.mute, fontSize: 12),
          ),
        ],
      ),
    ),
    _Caja(
      titulo: T.sprintCerradasPorDia,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          AspectRatio(
            aspectRatio: 2.2,
            child: CustomPaint(
              key: const Key('sprint-barras'),
              painter: _Barras(v),
            ),
          ),
          Text(
            T.sprintPromedio(_dec(v.ritmo)),
            style: TextStyle(color: C.mute, fontSize: 12),
          ),
        ],
      ),
    ),
  ];
}

void _texto(
  Canvas c,
  String t,
  Offset o, {
  Color? color,
  double size = 10,
  bool negrita = false,
  TextAlign align = TextAlign.left,
}) {
  final p = TextPainter(
    text: TextSpan(
      text: t,
      style: TextStyle(
        color: color ?? C.mute,
        fontSize: size,
        fontWeight: negrita ? FontWeight.w700 : FontWeight.w400,
      ),
    ),
    textDirection: TextDirection.ltr,
  )..layout();
  final dx = align == TextAlign.right
      ? -p.width
      : align == TextAlign.center
      ? -p.width / 2
      : 0.0;
  p.paint(c, o.translate(dx, -p.height / 2));
}

void _raya(
  Canvas c,
  Offset a,
  Offset b,
  Paint p, {
  double on = 6,
  double off = 4,
}) {
  final path = Path()
    ..moveTo(a.dx, a.dy)
    ..lineTo(b.dx, b.dy);
  for (final m in path.computeMetrics()) {
    for (double d = 0; d < m.length; d += on + off) {
      c.drawPath(m.extractPath(d, math.min(d + on, m.length)), p);
    }
  }
}

/// Burndown: tarjetas sin cerrar día por día, contra la recta ideal y con la proyección al ritmo de hoy.
class _Burndown extends CustomPainter {
  _Burndown(this.v);

  final SprintVista v;

  @override
  void paint(Canvas c, Size s) {
    const izq = 28.0, der = 10.0, arr = 8.0, aba = 24.0;
    final pw = s.width - izq - der, ph = s.height - arr - aba;
    final idx = v.dias.length - 1;
    final total = math.max(v.duracion, idx);
    final paso = math.max(1, (v.total / 4).ceil());
    final ymax = (paso * 4).toDouble();
    double x(num d) => izq + pw * d / total;
    double y(num n) => arr + ph * (1 - n / ymax);
    final rejilla = Paint()
      ..color = C.line
      ..strokeWidth = 1;
    for (var k = 0; k <= 4; k++) {
      c.drawLine(
        Offset(izq, y(k * paso)),
        Offset(s.width - der, y(k * paso)),
        rejilla,
      );
      _texto(
        c,
        '${k * paso}',
        Offset(izq - 6, y(k * paso)),
        align: TextAlign.right,
      );
    }
    final cada = math.max(1, (total / 4).ceil());
    for (var i = 0; i <= total; i += cada) {
      _texto(
        c,
        _fecha(v.inicio + i * Duration.millisecondsPerDay),
        Offset(x(i), s.height - 8),
        align: i == 0 ? TextAlign.left : TextAlign.center,
      );
    }
    _raya(
      c,
      Offset(x(0), y(v.total)),
      Offset(x(v.duracion), y(0)),
      Paint()
        ..color = C.mute
        ..strokeWidth = 1.6,
    );
    _raya(
      c,
      Offset(x(idx), arr),
      Offset(x(idx), arr + ph),
      Paint()
        ..color = C.mute
        ..strokeWidth = 1,
      on: 2,
      off: 4,
    );
    _texto(c, 'hoy', Offset(x(idx) + 4, arr + 8), color: C.fg);
    final ult = v.dias.last.restantes;
    if (v.vencidoHace == 0 && idx < total) {
      _raya(
        c,
        Offset(x(idx), y(ult)),
        Offset(x(total), y(v.proyectadas)),
        Paint()
          ..color = C.warn
          ..strokeWidth = 2,
        on: 2,
        off: 4,
      );
      c.drawCircle(
        Offset(x(total), y(v.proyectadas)),
        4,
        Paint()..color = C.warn,
      );
      _texto(
        c,
        '~${v.proyectadas}',
        Offset(x(total) - 8, y(v.proyectadas) + 14),
        color: C.fg,
        size: 11,
        negrita: true,
        align: TextAlign.right,
      );
    }
    final linea = Path();
    for (var i = 0; i < v.dias.length; i++) {
      final o = Offset(x(i), y(v.dias[i].restantes));
      i == 0 ? linea.moveTo(o.dx, o.dy) : linea.lineTo(o.dx, o.dy);
    }
    c.drawPath(
      linea,
      Paint()
        ..color = C.accent
        ..style = PaintingStyle.stroke
        ..strokeWidth = 2.5
        ..strokeJoin = StrokeJoin.round,
    );
    c.drawCircle(Offset(x(idx), y(ult)), 4.5, Paint()..color = C.accent);
    _texto(
      c,
      '$ult',
      Offset(x(idx) - 8, y(ult) - 12),
      color: C.fg,
      size: 11,
      negrita: true,
      align: TextAlign.right,
    );
  }

  @override
  bool shouldRepaint(_Burndown o) => o.v != v;
}

class _Barras extends CustomPainter {
  _Barras(this.v);

  final SprintVista v;

  @override
  void paint(Canvas c, Size s) {
    const aba = 18.0, arr = 16.0;
    final base = s.height - aba;
    final n = v.dias.length;
    final mx = math.max(1, v.dias.map((d) => d.cerradas).fold(0, math.max));
    final w = s.width / n;
    c.drawLine(Offset(0, base), Offset(s.width, base), Paint()..color = C.line);
    for (var i = 0; i < n; i++) {
      final d = v.dias[i];
      final alto = (base - arr) * d.cerradas / mx;
      final r = Rect.fromLTWH(i * w + w * 0.15, base - alto, w * 0.7, alto);
      if (d.cerradas > 0) {
        c.drawRRect(
          RRect.fromRectAndRadius(r, const Radius.circular(3)),
          Paint()..color = C.ok,
        );
        _texto(
          c,
          '${d.cerradas}',
          Offset(r.center.dx, r.top - 8),
          color: C.fg,
          align: TextAlign.center,
        );
      }
      if (n <= 12 || i % 2 == 0) {
        _texto(
          c,
          '${DateTime.fromMillisecondsSinceEpoch(d.dia).day}',
          Offset(r.center.dx, base + 10),
          align: TextAlign.center,
        );
      }
    }
    final prom = base - (base - arr) * v.ritmo / mx;
    _raya(
      c,
      Offset(0, prom),
      Offset(s.width, prom),
      Paint()
        ..color = C.mute
        ..strokeWidth = 1,
      on: 4,
      off: 4,
    );
  }

  @override
  bool shouldRepaint(_Barras o) => o.v != v;
}

// ------------------------------------------------------------------ C · Equipo

List<Widget> _equipo(SprintVista v) {
  final mayor = [
    ...v.personas,
    ...v.modulos,
  ].fold(1, (m, g) => math.max(m, g.total));
  Widget filas(List<GrupoSprint> lista, {required bool deTotal}) => Column(
    children: [
      for (final g in lista)
        Container(
          constraints: const BoxConstraints(minHeight: 56),
          padding: const EdgeInsets.symmetric(vertical: 8),
          decoration: BoxDecoration(
            border: Border(top: BorderSide(color: C.line)),
          ),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Row(
                children: [
                  Expanded(
                    child: Text(
                      g.nombre == 'Sin asignar' ? T.sprintSinAsignar : g.nombre,
                      overflow: TextOverflow.ellipsis,
                      style: TextStyle(
                        color: g.nombre == 'Sin asignar' ? C.warn : null,
                      ),
                    ),
                  ),
                  Text(
                    deTotal ? '${g.hechas} de ${g.total}' : '${g.total}',
                    style: TextStyle(color: C.mute, fontSize: 12),
                  ),
                ],
              ),
              const SizedBox(height: 6),
              _Apilada(g: g, ancho: g.total / mayor),
            ],
          ),
        ),
    ],
  );
  final transcurrido = v.vencidoHace > 0 ? v.duracion : v.transcurridos;
  return [
    if (v.tieneFechas)
      _Caja(
        titulo: T.sprintLineaTiempo,
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            LayoutBuilder(
              builder: (_, k) => SizedBox(
                height: 34,
                child: Stack(
                  children: [
                    Positioned(
                      top: 14,
                      left: 0,
                      right: 0,
                      child: Row(
                        children: [
                          for (var i = 0; i < v.duracion; i++)
                            Expanded(
                              child: Container(
                                height: 16,
                                margin: const EdgeInsets.symmetric(
                                  horizontal: 1,
                                ),
                                decoration: BoxDecoration(
                                  color:
                                      i <
                                          transcurrido +
                                              (v.vencidoHace > 0 ? 0 : 1)
                                      ? const Color(0xFFAAB3C9)
                                      : C.raised,
                                  borderRadius: BorderRadius.circular(3),
                                ),
                              ),
                            ),
                        ],
                      ),
                    ),
                    if (v.vencidoHace == 0)
                      Positioned(
                        left: (k.maxWidth * v.pctTiempo / 100 - 1).clamp(
                          0,
                          k.maxWidth,
                        ),
                        top: 8,
                        child: Container(width: 2, height: 28, color: C.fg),
                      ),
                    if (v.vencidoHace == 0)
                      Positioned(
                        left: (k.maxWidth * v.pctTiempo / 100 - 40).clamp(
                          0,
                          k.maxWidth - 80,
                        ),
                        top: 0,
                        child: SizedBox(
                          width: 80,
                          child: Text(
                            T.sprintHoy(_fecha(v.ahora)),
                            textAlign: TextAlign.center,
                            style: const TextStyle(
                              fontSize: 11,
                              fontWeight: FontWeight.w700,
                            ),
                          ),
                        ),
                      ),
                  ],
                ),
              ),
            ),
            const SizedBox(height: 6),
            Row(
              mainAxisAlignment: MainAxisAlignment.spaceBetween,
              children: [
                Text(
                  _fecha(v.inicio),
                  style: TextStyle(color: C.mute, fontSize: 12),
                ),
                Text(
                  v.vencidoHace > 0
                      ? T.sprintVencio(_dias(v.vencidoHace))
                      : '${v.hechas} de ${v.total} cerradas',
                  style: TextStyle(color: C.mute, fontSize: 12),
                ),
                Text(
                  _fecha(v.fin),
                  style: TextStyle(color: C.mute, fontSize: 12),
                ),
              ],
            ),
          ],
        ),
      ),
    _Caja(
      titulo: T.sprintPorPersona,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          const _Leyenda(),
          const SizedBox(height: 8),
          filas(v.personas, deTotal: false),
        ],
      ),
    ),
    _Caja(
      titulo: T.sprintPorModulo,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          const _Leyenda(),
          const SizedBox(height: 8),
          filas(v.modulos, deTotal: true),
          const SizedBox(height: 8),
          Text(
            T.sprintModuloNota,
            style: TextStyle(color: C.mute, fontSize: 12),
          ),
        ],
      ),
    ),
  ];
}
