// Lo que el celular sabe de los orquestadores: lo que devuelve `/api/m/orch` (la lista compacta) y
// `/api/m/orch/library` (los roles y los límites de la plantilla para armar uno nuevo).

import 'textos.dart';

/// Una aprobación de comando que un worker espera. `patron` es lo que se recordaría con «permitir siempre»; vacío si el
/// comando no es simple y por lo tanto no se puede dejar permitido de forma permanente.
class AprobacionOrq {
  AprobacionOrq({
    required this.id,
    required this.herramienta,
    required this.resumen,
    this.patron = '',
  });

  final String id;
  final String herramienta;
  final String resumen;
  final String patron;

  bool get sePuedeSiempre => patron.isNotEmpty;

  factory AprobacionOrq.desde(Map<String, dynamic> j) => AprobacionOrq(
    id: j['id'] as String? ?? '',
    herramienta: j['tool'] as String? ?? '',
    resumen: j['summary'] as String? ?? '',
    patron: j['pattern'] as String? ?? '',
  );
}

/// Un worker de un orquestador, con lo justo para listarlo.
class TrabajadorOrq {
  TrabajadorOrq({
    required this.id,
    required this.nombre,
    required this.estado,
    this.rol = '',
    this.modelo = '',
    this.esfuerzo = '',
    this.pasos = 0,
    this.maxPasos = 0,
    this.herramienta = '',
    this.arg = '',
    this.archivos = 0,
    this.resultado = '',
    this.error = '',
    this.pendientes = const [],
    this.aplicado = false,
    this.descartado = false,
    this.integrado = false,
    this.rama = '',
    this.tieneWorktree = false,
  });

  final String id;
  final String nombre;
  final String estado;
  final String rol;
  final String modelo;
  final String esfuerzo;
  final int pasos;
  final int maxPasos;
  final String herramienta;
  final String arg;
  final int archivos;
  final String resultado;
  final String error;
  final List<AprobacionOrq> pendientes;
  final bool aplicado;
  final bool descartado;
  final bool integrado;
  final String rama;
  final bool tieneWorktree;

  /// Estados en los que el worker todavía no terminó (en cola, trabajando o esperando un permiso).
  bool get activo => const {'queued', 'running', 'waiting'}.contains(estado);

  bool get espera => pendientes.isNotEmpty;

  /// Terminó con cambios que nadie aplicó ni descartó y que no están en un run.
  bool get suelto =>
      tieneWorktree && !aplicado && !descartado && !integrado && archivos > 0 && !activo;

  factory TrabajadorOrq.desde(Map<String, dynamic> j) => TrabajadorOrq(
    id: j['id'] as String? ?? '',
    nombre: j['name'] as String? ?? '',
    estado: j['status'] as String? ?? '',
    rol: j['role'] as String? ?? '',
    modelo: j['model'] as String? ?? '',
    esfuerzo: j['effort'] as String? ?? '',
    pasos: (j['turns'] as num?)?.toInt() ?? 0,
    maxPasos: (j['maxTurns'] as num?)?.toInt() ?? 0,
    herramienta: j['tool'] as String? ?? '',
    arg: j['toolArg'] as String? ?? '',
    archivos: (j['files'] as num?)?.toInt() ?? 0,
    resultado: j['result'] as String? ?? '',
    error: j['err'] as String? ?? '',
    pendientes: [
      for (final x in (j['pending'] as List? ?? const []))
        if (x is Map) AprobacionOrq.desde(x.cast<String, dynamic>()),
    ],
    aplicado: j['applied'] == true,
    descartado: j['discarded'] == true,
    integrado: j['integrated'] == true,
    rama: j['branch'] as String? ?? '',
    tieneWorktree: j['worktree'] == true,
  );
}

/// Un run: la rama donde se juntan los workers de un repo, lista para aplicar a tu repo o descartar.
class RunOrq {
  RunOrq({
    required this.id,
    required this.repo,
    required this.rama,
    this.archivos = const [],
    this.resumen = '',
  });

  final String id;
  final String repo;
  final String rama;
  final List<String> archivos;
  final String resumen;

  factory RunOrq.desde(Map<String, dynamic> j) => RunOrq(
    id: j['id'] as String? ?? '',
    repo: j['repo'] as String? ?? '',
    rama: j['branch'] as String? ?? '',
    archivos: [for (final f in (j['files'] as List? ?? const [])) '$f'],
    resumen: j['stat'] as String? ?? '',
  );
}

/// Los límites de un orquestador. Los mismos campos que el servidor acepta al crear y al ajustar.
class LimitesOrq {
  const LimitesOrq({
    this.enParalelo = 3,
    this.total = 4,
    this.tiempoSeg = 900,
    this.pasos = 40,
    this.cuotaPct = 80,
    this.rondas = 2,
  });

  final int enParalelo;
  final int total;
  final int tiempoSeg;
  final int pasos;
  final int cuotaPct;
  final int rondas;

  LimitesOrq copiar({
    int? enParalelo,
    int? total,
    int? tiempoSeg,
    int? pasos,
    int? cuotaPct,
    int? rondas,
  }) => LimitesOrq(
    enParalelo: enParalelo ?? this.enParalelo,
    total: total ?? this.total,
    tiempoSeg: tiempoSeg ?? this.tiempoSeg,
    pasos: pasos ?? this.pasos,
    cuotaPct: cuotaPct ?? this.cuotaPct,
    rondas: rondas ?? this.rondas,
  );

  factory LimitesOrq.desde(Map<String, dynamic> j) => LimitesOrq(
    enParalelo: (j['maxParallel'] as num?)?.toInt() ?? 3,
    total: (j['maxTotal'] as num?)?.toInt() ?? 4,
    tiempoSeg: (j['timeoutSec'] as num?)?.toInt() ?? 900,
    pasos: (j['maxTurns'] as num?)?.toInt() ?? 40,
    cuotaPct: (j['quotaPct'] as num?)?.toInt() ?? 80,
    rondas: (j['maxRounds'] as num?)?.toInt() ?? 2,
  );

  /// Cuerpo de `PUT /api/orch/{id}/limits`.
  Map<String, int> aJson() => {
    'MaxParallel': enParalelo,
    'MaxTotal': total,
    'TimeoutSec': tiempoSeg,
    'MaxTurns': pasos,
    'QuotaPct': cuotaPct,
    'MaxRounds': rondas,
  };
}

/// Una carpeta donde un orquestador puede trabajar, con sus reglas.
class CarpetaOrq {
  CarpetaOrq({required this.ruta, this.soloLectura = false, this.roles = const []});

  final String ruta;
  final bool soloLectura;

  /// Roles que pueden entrar; vacío = cualquiera.
  final List<String> roles;

  factory CarpetaOrq.desde(Map<String, dynamic> j) => CarpetaOrq(
    ruta: j['path'] as String? ?? '',
    soloLectura: j['readOnly'] == true,
    roles: [for (final r in (j['roles'] as List? ?? const [])) '$r'],
  );
}

/// Un comando que la sesión del orquestador dejó corriendo en segundo plano.
class FondoOrq {
  FondoOrq({required this.desc, required this.desde});

  final String desc;
  final DateTime desde;

  factory FondoOrq.desde(Map<String, dynamic> j) => FondoOrq(
    desc: j['desc'] as String? ?? 'comando',
    desde: DateTime.fromMillisecondsSinceEpoch((j['since'] as num?)?.toInt() ?? 0),
  );
}

/// Un orquestador: su sesión de Claude, sus límites, sus workers y sus runs.
class Orq {
  Orq({
    required this.id,
    required this.nombre,
    required this.cuenta,
    required this.estado,
    required this.viva,
    required this.limites,
    this.cwd = '',
    this.modelo = '',
    this.esfuerzo = '',
    this.carpetas = const [],
    this.roles = const [],
    this.trabajadores = const [],
    this.runs = const [],
    this.pendientes = 0,
    this.activos = 0,
    this.fondo = const [],
  });

  final String id;
  final String nombre;
  final String cuenta;

  /// Carpeta base del orquestador (donde viven su memoria y sus reglas).
  final String cwd;
  final String modelo;
  final String esfuerzo;

  /// Estado de la sesión de Claude del orquestador: idle, working, attention…
  final String estado;
  final bool viva;
  final LimitesOrq limites;
  final List<CarpetaOrq> carpetas;
  final List<String> roles;
  final List<TrabajadorOrq> trabajadores;
  final List<RunOrq> runs;

  /// Aprobaciones de workers que esperan a la persona.
  final int pendientes;

  /// Workers en cola o trabajando.
  final int activos;

  bool get esperaOk => pendientes > 0;
  /// Comandos que la propia sesión del orquestador dejó corriendo (no son workers): sin esto un orquestador midiendo algo
  /// se vería quieto.
  final List<FondoOrq> fondo;

  bool get trabajando => activos > 0 || estado == 'working' || fondo.isNotEmpty;

  /// Lo que se pierde si se borra: workers en marcha, copias en disco, ramas y runs sin aplicar.
  int get enMarcha => trabajadores.where((t) => t.activo).length;
  int get worktrees => trabajadores.where((t) => t.tieneWorktree && !t.aplicado && !t.descartado).length;
  int get ramas => trabajadores.where((t) => t.rama.isNotEmpty && !t.aplicado && !t.descartado).length;
  int get runsSinAplicar => runs.length;

  /// Las aprobaciones de todos los workers juntas, la más vieja primero, cada una con el worker que la pide.
  List<({TrabajadorOrq worker, AprobacionOrq aprobacion})> get aprobaciones => [
    for (final t in trabajadores)
      for (final a in t.pendientes) (worker: t, aprobacion: a),
  ];

  factory Orq.desde(Map<String, dynamic> j) {
    final cfg = (j['config'] as Map?)?.cast<String, dynamic>() ?? const {};
    final repos = {
      for (final r in (cfg['repos'] as List? ?? const []))
        if (r is Map) r['path'] as String? ?? '': CarpetaOrq.desde(r.cast<String, dynamic>()),
    };
    return Orq(
      id: j['id'] as String? ?? '',
      nombre: j['name'] as String? ?? '',
      cuenta: j['profile'] as String? ?? '',
      cwd: j['cwd'] as String? ?? '',
      modelo: j['model'] as String? ?? '',
      esfuerzo: j['effort'] as String? ?? '',
      estado: j['state'] as String? ?? '',
      viva: j['alive'] == true,
      limites: LimitesOrq.desde(cfg),
      carpetas: [
        for (final f in (cfg['folders'] as List? ?? const []))
          repos['$f'] ?? CarpetaOrq(ruta: '$f'),
      ],
      roles: [for (final r in (cfg['roles'] as List? ?? const [])) '$r'],
      trabajadores: [
        for (final w in (j['workers'] as List? ?? const []))
          if (w is Map) TrabajadorOrq.desde(w.cast<String, dynamic>()),
      ],
      runs: [
        for (final r in (j['runs'] as List? ?? const []))
          if (r is Map) RunOrq.desde(r.cast<String, dynamic>()),
      ],
      pendientes: (j['pending'] as num?)?.toInt() ?? 0,
      activos: (j['active'] as num?)?.toInt() ?? 0,
      fondo: [
        for (final b in (j['background'] as List? ?? const []))
          if (b is Map) FondoOrq.desde(b.cast<String, dynamic>()),
      ],
    );
  }
}

/// Un rol de la biblioteca de la PC, como lo ve el celular: solo se elige y se ajusta por corrida.
class RolOrq {
  RolOrq({
    required this.nombre,
    this.descripcion = '',
    this.modo = 'edit',
    this.modelo = '',
    this.esfuerzo = '',
    this.pasos = 0,
  });

  final String nombre;
  final String descripcion;
  final String modo;
  final String modelo;
  final String esfuerzo;
  final int pasos;

  factory RolOrq.desde(Map<String, dynamic> j) => RolOrq(
    nombre: j['name'] as String? ?? '',
    descripcion: j['description'] as String? ?? '',
    modo: j['mode'] as String? ?? 'edit',
    modelo: j['model'] as String? ?? '',
    esfuerzo: j['effort'] as String? ?? '',
    pasos: (j['maxTurns'] as num?)?.toInt() ?? 0,
  );
}

/// Lo que hace falta para armar un orquestador nuevo desde el celular.
class BibliotecaOrq {
  BibliotecaOrq({
    required this.roles,
    required this.limites,
    this.rolesPorDefecto = const [],
  });

  final List<RolOrq> roles;
  final LimitesOrq limites;

  /// Los roles que trae marcados la plantilla de coordinador.
  final List<String> rolesPorDefecto;

  factory BibliotecaOrq.desde(Map<String, dynamic> j) => BibliotecaOrq(
    roles: [
      for (final r in (j['roles'] as List? ?? const []))
        if (r is Map) RolOrq.desde(r.cast<String, dynamic>()),
    ],
    limites: LimitesOrq.desde((j['limits'] as Map?)?.cast<String, dynamic>() ?? const {}),
    rolesPorDefecto: [
      for (final r in ((j['limits'] as Map?)?['roles'] as List? ?? const [])) '$r',
    ],
  );
}

/// Qué toca ahora en un orquestador, para que la persona no tenga que deducirlo del tablero. [urgente] marca lo que
/// espera a la persona (un permiso o un run para revisar); el resto es información.
class QueSigue {
  const QueSigue(this.titulo, this.detalle, {this.urgente = false});

  final String titulo;
  final String detalle;
  final bool urgente;
}

/// El flujo es siempre el mismo: la persona habla con el orquestador, él reparte en workers, el servidor junta solo lo
/// que cada worker termina en un run, y la persona decide al final qué hacer con ese run. Esta función dice en cuál de
/// esos momentos está el orquestador.
QueSigue queSigue(Orq o) {
  if (!o.viva) return const QueSigue(T.sigueDetenidoTitulo, T.sigueDetenidoDetalle);
  final ap = o.aprobaciones.firstOrNull;
  if (ap != null) {
    return QueSigue(T.sigueGestionTitulo, T.sigueGestionDetalle(ap.worker.nombre), urgente: true);
  }
  if (o.fondo.isNotEmpty) {
    final f = o.fondo.first;
    return QueSigue(
      T.sigueFondoTitulo,
      T.sigueFondoDetalle(f.desc, o.fondo.length - 1, DateTime.now().difference(f.desde)),
    );
  }
  final act = o.trabajadores.where((t) => t.activo).toList();
  if (act.isNotEmpty) {
    return QueSigue(T.sigueTrabajandoTitulo, T.sigueTrabajandoDetalle(act.first.nombre, act.length - 1));
  }
  if (o.runs.isNotEmpty) {
    final n = o.runs.fold(0, (a, r) => a + r.archivos.length);
    return QueSigue(T.sigueRevisarTitulo, T.sigueRevisarDetalle(n), urgente: true);
  }
  if (o.trabajadores.any((t) => t.suelto)) {
    return const QueSigue(T.sigueSueltosTitulo, T.sigueSueltosDetalle, urgente: true);
  }
  if (o.trabajadores.isEmpty) return const QueSigue(T.sigueInicioTitulo, T.sigueInicioDetalle);
  return const QueSigue(T.sigueNadaTitulo, T.sigueNadaDetalle);
}
