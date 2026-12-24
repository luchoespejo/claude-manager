import 'idioma.dart';

/// Lo que la app lee de `GET /api/state` del servidor. Solo lo que usan las pantallas de sesiones;
/// los campos que no se conocen se ignoran, para que el servidor pueda agregar sin romper la app.
class Workspace {
  Workspace({required this.id, required this.nombre, required this.color});

  final String id;
  final String nombre;
  final String color;

  factory Workspace.desde(Map<String, dynamic> j) => Workspace(
    id: j['id'] as String,
    nombre: j['name'] as String? ?? '',
    color: j['color'] as String? ?? '',
  );
}

class Sesion {
  Sesion({
    required this.id,
    required this.workspace,
    required this.nombre,
    required this.perfil,
    required this.cwd,
    required this.tipo,
    required this.viva,
    required this.estado,
    required this.detalle,
    required this.esOrquestador,
    this.conversacion = '',
    this.contexto,
    this.cache,
    this.movimiento,
    this.agentes = const [],
    this.fondo = const [],
    this.inactivoMs,
    this.worktreeRuta = '',
    this.worktreeRama = '',
    this.etiqueta = '',
  }) : recibida = DateTime.now();

  final String id;
  final String workspace;
  final String nombre;

  /// Id corto que el servidor manda solo cuando otra sesión del workspace se llama igual.
  final String etiqueta;
  final String perfil;
  final String cwd;

  /// `claude` o `shell`.
  final String tipo;
  final bool viva;

  /// `idle`, `working` o `attention`, como lo calcula el servidor.
  final String estado;
  final String detalle;

  /// Una sesión de Claude que reparte trabajo en workers. Las pantallas de Código la dejan aparte.
  final bool esOrquestador;

  /// Id de la conversación de Claude que tiene abierta (para marcarla «actual» en el historial).
  final String conversacion;

  /// Porcentaje de la ventana de contexto usado, si la sesión lo informó.
  final int? contexto;

  /// Caché de prompt de la sesión según su última respuesta; null si todavía no hubo ninguna.
  final CacheSesion? cache;

  /// Último movimiento de la sesión según el servidor; null si todavía no hubo desde que arrancó (una sesión dormida).
  final DateTime? movimiento;

  /// Los subagentes que Claude tiene corriendo ahora en esta sesión (el tipo de cada uno). Vacío si no hay ninguno.
  final List<String> agentes;

  /// Comandos que Claude dejó corriendo en segundo plano (su descripción). La sesión puede verse quieta y aun así estar
  /// midiendo o compilando algo.
  final List<String> fondo;

  /// Cuánto hacía que la sesión no se movía cuando el servidor armó la respuesta (la terminal o claude, lo más reciente).
  /// Es relativo al servidor: así no depende de que el reloj del celular coincida con el suyo. Null si no hubo movimiento.
  final int? inactivoMs;

  /// Worktree de git que se armó junto con la sesión (carpeta y rama); vacíos si la sesión no tiene uno.
  final String worktreeRuta;
  final String worktreeRama;
  bool get tieneWorktree => worktreeRuta.isNotEmpty;

  /// Cuándo llegó esta respuesta al celular: sirve para sumarle a [inactivoMs] lo que pasó desde entonces.
  final DateTime recibida;

  /// Cuánto hace que la sesión no se mueve, ahora mismo.
  Duration? get inactiva => inactivoMs == null
      ? null
      : Duration(milliseconds: inactivoMs!) +
            DateTime.now().difference(recibida);

  factory Sesion.desde(Map<String, dynamic> j) => Sesion(
    id: j['id'] as String,
    workspace: j['workspace'] as String? ?? '',
    nombre: j['name'] as String? ?? '',
    perfil: j['profile'] as String? ?? '',
    cwd: j['cwd'] as String? ?? '',
    tipo: j['kind'] as String? ?? 'claude',
    viva: j['alive'] as bool? ?? false,
    estado: j['state'] as String? ?? 'idle',
    detalle: j['detail'] as String? ?? '',
    esOrquestador: j['orchestrator'] != null,
    conversacion: j['claudeSession'] as String? ?? '',
    contexto: ((j['status'] as Map?)?['context'] as num?)?.toInt(),
    cache: CacheSesion.desde((j['status'] as Map?)?['cache']),
    movimiento: (j['activeAt'] as num?) == null
        ? null
        : DateTime.fromMillisecondsSinceEpoch((j['activeAt'] as num).toInt()),
    agentes: [
      for (final a in (j['agents'] as List?) ?? const [])
        (a as Map)['type'] as String? ?? 'agente',
    ],
    fondo: [
      for (final b in (j['background'] as List?) ?? const [])
        (b as Map)['desc'] as String? ?? 'comando',
    ],
    inactivoMs: (j['idleMs'] as num?)?.toInt(),
    worktreeRuta: (j['worktree'] as Map?)?['path'] as String? ?? '',
    worktreeRama: (j['worktree'] as Map?)?['branch'] as String? ?? '',
    etiqueta: j['tag'] as String? ?? '',
  );

  /// El nombre con el que se muestra: con el id corto si hay otra sesión igual en el workspace.
  String get rotulo => etiqueta.isEmpty ? nombre : '$nombre · $etiqueta';
}

/// Qué hay en el worktree de una sesión antes de ofrecer borrarlo.
class EstadoWorktree {
  const EstadoWorktree({
    required this.existe,
    required this.rama,
    required this.sinCommitear,
    required this.sinSubir,
  });

  final bool existe;
  final String rama;

  /// Archivos con cambios sin commitear (o sin trackear).
  final int sinCommitear;

  /// Commits propios de la rama que no están en ningún remoto.
  final int sinSubir;

  /// Algo que se perdería al borrar el worktree.
  bool get pendiente => sinCommitear > 0 || sinSubir > 0;

  factory EstadoWorktree.desde(Map<String, dynamic> j) => EstadoWorktree(
    existe: j['exists'] as bool? ?? false,
    rama: j['branch'] as String? ?? '',
    sinCommitear: (j['dirty'] as num?)?.toInt() ?? 0,
    sinSubir: (j['unpushed'] as num?)?.toInt() ?? 0,
  );
}

/// Una tarea de la lista de un workspace (la misma que muestra la PC en su pestaña «Tareas»).
class Tarea {
  Tarea({
    required this.id,
    required this.workspace,
    required this.texto,
    required this.hecha,
  });

  final String id;
  final String workspace;
  final String texto;
  final bool hecha;

  factory Tarea.desde(Map<String, dynamic> j) => Tarea(
    id: j['id'] as String? ?? '',
    workspace: j['workspace'] as String? ?? '',
    texto: j['text'] as String? ?? '',
    hecha: j['done'] as bool? ?? false,
  );
}

class Estado {
  Estado({
    required this.boot,
    required this.workspaces,
    required this.sesiones,
    this.tareas = const [],
  });

  /// Cambia cada vez que el servidor arranca: sirve para saber que se reinició.
  final String boot;
  final List<Workspace> workspaces;
  final List<Sesion> sesiones;
  final List<Tarea> tareas;

  factory Estado.desde(Map<String, dynamic> j) => Estado(
    boot: j['boot'] as String? ?? '',
    workspaces: [
      for (final w in (j['workspaces'] as List? ?? const []))
        Workspace.desde(w as Map<String, dynamic>),
    ],
    sesiones: [
      for (final s in (j['sessions'] as List? ?? const []))
        Sesion.desde(s as Map<String, dynamic>),
    ],
    tareas: [
      for (final t in (j['tasks'] as List? ?? const []))
        Tarea.desde(t as Map<String, dynamic>),
    ],
  );
}

/// Un pedido de permiso que Claude dejó abierto en una sesión (`GET /api/permissions`).
class Permiso {
  Permiso({
    required this.id,
    required this.sesion,
    required this.herramienta,
    required this.entrada,
    required this.creado,
  });

  final String id;
  final String sesion;
  final String herramienta;
  final Map<String, dynamic> entrada;
  final double creado;

  /// `AskUserQuestion` no se aprueba ni se rechaza: es una pregunta con opciones (pantalla propia, más adelante).
  bool get esPregunta => herramienta == 'AskUserQuestion';

  /// Las preguntas de un `AskUserQuestion`, ya leídas. Vacío si la herramienta no es una pregunta o no trae ninguna.
  List<PreguntaClaude> get preguntas {
    final qs = entrada['questions'];
    if (!esPregunta || qs is! List) return const [];
    return [
      for (final q in qs)
        if (q is Map<String, dynamic>) PreguntaClaude.desde(q),
    ];
  }

  /// Lo que se muestra en la fila: el comando si es una terminal, la ruta si toca un archivo, y si no,
  /// el primer texto que traiga la entrada. Una sola línea: el detalle completo es de la hoja de permiso.
  String get resumen {
    if (esPregunta && preguntas.isNotEmpty) return preguntas.first.pregunta;
    for (final k in const [
      'command',
      'file_path',
      'path',
      'url',
      'pattern',
      'description',
    ]) {
      final v = entrada[k];
      if (v is String && v.isNotEmpty) return v.split('\n').first;
    }
    for (final v in entrada.values) {
      if (v is String && v.isNotEmpty) return v.split('\n').first;
    }
    return herramienta;
  }

  factory Permiso.desde(Map<String, dynamic> j) => Permiso(
    id: j['id'] as String,
    sesion: j['sid'] as String? ?? '',
    herramienta: j['tool'] as String? ?? '',
    entrada: (j['input'] as Map?)?.cast<String, dynamic>() ?? const {},
    creado: (j['created'] as num?)?.toDouble() ?? 0,
  );
}

/// Un mensaje de la conversación (`/ws/chat/{id}`): lo que escribiste, lo que respondió Claude o una herramienta que usó.
class Mensaje {
  Mensaje({
    required this.id,
    required this.rol,
    required this.texto,
    this.herramienta = '',
  });

  final String id;

  /// `user`, `assistant` o `tool`.
  final String rol;
  final String texto;

  /// Nombre de la herramienta cuando `rol` es `tool` (Bash, Edit…).
  final String herramienta;

  factory Mensaje.desde(Map<String, dynamic> j) => Mensaje(
    id: j['id'] as String? ?? '',
    rol: j['role'] as String? ?? 'assistant',
    texto: j['text'] as String? ?? '',
    herramienta: j['name'] as String? ?? '',
  );
}

/// Una entrada de la carpeta de la sesión (`/files`).
class Entrada {
  Entrada({required this.nombre, required this.carpeta});

  final String nombre;
  final bool carpeta;
}

/// Un archivo con cambios en `git status`. `x` es el estado en el stage y `y` el de la carpeta; el servidor usa
/// `.` para «sin cambios» (formato porcelain v2).
class CambioGit {
  CambioGit({
    required this.ruta,
    required this.x,
    required this.y,
    required this.tipo,
  });

  final String ruta;
  final String x;
  final String y;

  /// `change`, `rename`, `conflict` o `untracked`.
  final String tipo;

  /// Qué diff pedir: archivo nuevo, lo que está en el stage (si en la carpeta no hay más cambios) o lo de la carpeta.
  String get modoDiff {
    if (tipo == 'untracked') return 'untracked';
    if (y == '.' && x != '.') return 'staged';
    return 'worktree';
  }

  /// Letra corta para la fila: M modificado, A agregado, D borrado, R renombrado, U conflicto, ?? nuevo.
  String get letra {
    if (tipo == 'untracked') return '??';
    if (tipo == 'conflict') return 'U';
    final c = y != '.' ? y : x;
    return c == '.' ? 'M' : c;
  }

  factory CambioGit.desde(Map<String, dynamic> j) => CambioGit(
    ruta: j['path'] as String? ?? '',
    x: j['x'] as String? ?? '.',
    y: j['y'] as String? ?? '.',
    tipo: j['kind'] as String? ?? 'change',
  );
}

class CommitGit {
  CommitGit({required this.hash, required this.asunto, required this.en});

  final String hash;
  final String asunto;

  /// Segundos desde 1970.
  final int en;

  String get corto => hash.length > 7 ? hash.substring(0, 7) : hash;

  factory CommitGit.desde(Map<String, dynamic> j) => CommitGit(
    hash: j['hash'] as String? ?? '',
    asunto: j['subject'] as String? ?? '',
    en: (j['at'] as num?)?.toInt() ?? 0,
  );
}

/// Estado de git de una sesión: rama, adelanto respecto del remoto, cambios sin commitear y últimos commits.
class EstadoGit {
  EstadoGit({
    required this.hayRepo,
    this.rama = '',
    this.carpeta = '',
    this.porSubir = 0,
    this.porBajar = 0,
    this.cambios = const [],
    this.commits = const [],
  });

  final bool hayRepo;
  final String rama;

  /// Nombre de la carpeta del repositorio: la sesión queda atada a la carpeta con que se abrió, y la rama que se ve
  /// es la de esa carpeta, no la de otra copia del proyecto.
  final String carpeta;
  final int porSubir;
  final int porBajar;
  final List<CambioGit> cambios;
  final List<CommitGit> commits;

  factory EstadoGit.desde(
    Map<String, dynamic> estado,
    Map<String, dynamic>? grafo,
  ) {
    if (estado['repo'] != true) return EstadoGit(hayRepo: false);
    return EstadoGit(
      hayRepo: true,
      rama: estado['branch'] as String? ?? '',
      carpeta: estado['name'] as String? ?? '',
      porSubir: (estado['ahead'] as num?)?.toInt() ?? 0,
      porBajar: (estado['behind'] as num?)?.toInt() ?? 0,
      cambios: [
        for (final f in (estado['files'] as List? ?? const []))
          CambioGit.desde(f as Map<String, dynamic>),
      ],
      commits: [
        for (final c in (grafo?['commits'] as List? ?? const []))
          CommitGit.desde(c as Map<String, dynamic>),
      ],
    );
  }
}

/// Una conversación anterior de la carpeta de la sesión (`/chats`).
class Conversacion {
  Conversacion({required this.id, required this.titulo, required this.en});

  final String id;
  final String titulo;
  final int en;

  factory Conversacion.desde(Map<String, dynamic> j) => Conversacion(
    id: j['id'] as String? ?? '',
    titulo: j['title'] as String? ?? '',
    en: (j['at'] as num?)?.toInt() ?? 0,
  );
}

/// Una conversación de cualquier cuenta y carpeta (`/api/m/chats`), con lo necesario para retomarla: la carpeta y la cuenta
/// que la creó. El archivo vive en la carpeta de esa cuenta, así que solo con ella se puede retomar.
class ChatRetomable {
  ChatRetomable({
    required this.id,
    required this.titulo,
    required this.en,
    required this.carpeta,
    required this.nombre,
    required this.cuenta,
  });

  final String id;
  final String titulo;
  final int en;
  final String carpeta;
  final String nombre;
  final String cuenta;

  factory ChatRetomable.desde(Map<String, dynamic> j) => ChatRetomable(
    id: j['id'] as String? ?? '',
    titulo: j['title'] as String? ?? '',
    en: (j['at'] as num?)?.toInt() ?? 0,
    carpeta: j['path'] as String? ?? '',
    nombre: j['name'] as String? ?? '',
    cuenta: j['profile'] as String? ?? '',
  );
}

/// Una pregunta con opciones que Claude le hace a la persona (`AskUserQuestion`).
class PreguntaClaude {
  PreguntaClaude({
    required this.pregunta,
    required this.encabezado,
    required this.opciones,
    required this.multiple,
  });

  final String pregunta;
  final String encabezado;
  final List<OpcionPregunta> opciones;

  /// Se pueden marcar varias opciones.
  final bool multiple;

  factory PreguntaClaude.desde(Map<String, dynamic> j) => PreguntaClaude(
    pregunta: j['question'] as String? ?? '',
    encabezado: j['header'] as String? ?? '',
    multiple: j['multiSelect'] == true,
    opciones: [
      for (final o in (j['options'] as List? ?? const []))
        OpcionPregunta(
          etiqueta: (o as Map)['label'] as String? ?? '',
          detalle: o['description'] as String? ?? '',
        ),
    ],
  );
}

class OpcionPregunta {
  OpcionPregunta({required this.etiqueta, required this.detalle});

  final String etiqueta;
  final String detalle;
}

/// Una cuenta de Claude de la PC (`/api/profiles`): la que se elige al abrir una sesión.
class Cuenta {
  Cuenta({
    required this.nombre,
    required this.etiqueta,
    required this.color,
    required this.porDefecto,
  });

  final String nombre;
  final String etiqueta;
  final String color;
  final bool porDefecto;

  factory Cuenta.desde(Map<String, dynamic> j) => Cuenta(
    nombre: j['name'] as String? ?? '',
    etiqueta: (j['label'] as String?)?.isNotEmpty == true
        ? j['label'] as String
        : (j['name'] as String? ?? ''),
    color: j['color'] as String? ?? '',
    porDefecto: j['default'] == '1',
  );
}

/// Un límite de uso de una cuenta: porcentaje gastado y cuándo se renueva.
class Ventana {
  Ventana({required this.pct, this.renueva});

  final double pct;

  /// Cuándo se renueva. Claude lo informa como segundos desde 1970 (número o texto) o como fecha ISO.
  final DateTime? renueva;

  static Ventana? desde(Object? j) {
    if (j is! Map || j['pct'] is! num) return null;
    return Ventana(
      pct: (j['pct'] as num).toDouble(),
      renueva: _fecha(j['resets_at']),
    );
  }

  static DateTime? _fecha(Object? v) {
    if (v is num) return DateTime.fromMillisecondsSinceEpoch(v.toInt() * 1000);
    if (v is String) {
      final n = num.tryParse(v);
      if (n != null) {
        return DateTime.fromMillisecondsSinceEpoch(n.toInt() * 1000);
      }
      return DateTime.tryParse(v)?.toLocal();
    }
    return null;
  }
}

/// La caché de prompt de una sesión. Mientras está viva, el próximo mensaje cuesta una fracción; si venció, Claude recarga
/// todo el contexto a precio completo. El servidor manda la hora de la última respuesta y la duración, y el resto se
/// calcula acá para que la cuenta regresiva corra sin pedir nada.
class CacheSesion {
  CacheSesion({
    required this.tokens,
    required this.ttl,
    required this.respondio,
  });

  final int tokens;
  final Duration ttl;

  /// Hora de la última respuesta de Claude.
  final DateTime respondio;

  DateTime get vence => respondio.add(ttl);

  /// Lo que falta para que venza; cero o negativo si ya venció.
  Duration restante([DateTime? ahora]) =>
      vence.difference(ahora ?? DateTime.now());

  static CacheSesion? desde(Object? j) {
    if (j is! Map || j['at'] is! num || j['ttl'] is! num) return null;
    return CacheSesion(
      tokens: (j['tokens'] as num?)?.toInt() ?? 0,
      ttl: Duration(seconds: (j['ttl'] as num).toInt()),
      respondio: DateTime.fromMillisecondsSinceEpoch((j['at'] as num).toInt()),
    );
  }
}

/// El consumo de una cuenta, tal como lo informa Claude Code a la PC (`/api/usage`).
class ConsumoCuenta {
  ConsumoCuenta({this.cincoHoras, this.semana, this.actualizado});

  final Ventana? cincoHoras;
  final Ventana? semana;

  /// Cuándo llegó el último dato.
  final DateTime? actualizado;

  bool get hayDatos => cincoHoras != null || semana != null;

  factory ConsumoCuenta.desde(Map<String, dynamic> j) => ConsumoCuenta(
    cincoHoras: Ventana.desde(j['five_hour']),
    semana: Ventana.desde(j['seven_day']),
    actualizado: j['at'] is num
        ? DateTime.fromMillisecondsSinceEpoch((j['at'] as num).toInt() * 1000)
        : null,
  );
}

class OpcionModelo {
  OpcionModelo({
    required this.valor,
    required this.etiqueta,
    this.descripcion = '',
    this.contexto = 0,
    this.salidaMax = 0,
    this.esfuerzos = const [],
    this.esfuerzoPorDefecto = '',
    this.rapido = false,
    this.masModelos = false,
  });

  /// Lo que va en `--model`; vacío = el de la cuenta.
  final String valor;
  final String etiqueta;
  final String descripcion;

  /// Tokens de contexto y de salida máxima; 0 = el catálogo no lo dice.
  final int contexto;
  final int salidaMax;

  /// Niveles de pensamiento que admite este modelo (vacío = no se elige) y el que usa si no se elige ninguno.
  final List<String> esfuerzos;
  final String esfuerzoPorDefecto;
  final bool rapido;

  /// Va en «Más modelos», como en /model de Claude Code.
  final bool masModelos;

  factory OpcionModelo.desde(Map<String, dynamic> j) => OpcionModelo(
    valor: j['value'] as String? ?? '',
    etiqueta: j['label'] as String? ?? '',
    descripcion: j['description'] as String? ?? '',
    contexto: (j['context'] as num?)?.toInt() ?? 0,
    salidaMax: (j['maxOutput'] as num?)?.toInt() ?? 0,
    esfuerzos: [for (final e in (j['efforts'] as List? ?? const [])) '$e'],
    esfuerzoPorDefecto: j['defaultEffort'] as String? ?? '',
    rapido: j['fast'] == true,
    masModelos: j['section'] == 'overflow',
  );
}

/// Los modelos de una cuenta y cuál usa hoy cuando no se elige ninguno (`current`).
class CatalogoModelos {
  CatalogoModelos({required this.modelos, required this.actual});

  final List<OpcionModelo> modelos;
  final String actual;

  OpcionModelo? get deHoy {
    for (final m in modelos) {
      if (m.valor == actual) return m;
    }
    return null;
  }

  /// El modelo elegido; con `''` (por defecto), el que usa la cuenta hoy.
  OpcionModelo? efectivo(String valor) {
    if (valor.isEmpty) return deHoy;
    for (final m in modelos) {
      if (m.valor == valor) return m;
    }
    return null;
  }

  factory CatalogoModelos.desde(Map<String, dynamic> j) => CatalogoModelos(
    modelos: [
      for (final m in (j['models'] as List? ?? const []))
        OpcionModelo.desde((m as Map).cast<String, dynamic>()),
    ],
    actual: j['current'] as String? ?? '',
  );
}

/// Plan y correo de una cuenta, como los muestra el selector de la PC.
class InfoCuenta {
  InfoCuenta({this.plan = '', this.correo = '', this.organizacion = ''});

  final String plan;
  final String correo;
  final String organizacion;

  factory InfoCuenta.desde(Map<String, dynamic> j) => InfoCuenta(
    plan: j['plan'] as String? ?? '',
    correo: j['email'] as String? ?? '',
    organizacion: j['org'] as String? ?? '',
  );

  /// El correo y, si aporta algo, la organización (Claude pone «`correo`'s Organization» a las cuentas personales).
  String get linea => [
    correo,
    if (organizacion.isNotEmpty && organizacion != "$correo's Organization")
      organizacion,
  ].where((x) => x.isNotEmpty).join(' · ');

  String get planLegible => switch (plan) {
    'pro' => 'Pro',
    'max' => 'Max',
    'team' => 'Team',
    'enterprise' => 'Enterprise',
    'free' => 'Free',
    _ => plan,
  };
}

/// 1000000 → «1M», 200000 → «200k».
String abreviar(int n) {
  if (n >= 1000000) {
    final m = n / 1000000;
    return '${m == m.roundToDouble() ? m.round() : m.toStringAsFixed(1)}M';
  }
  if (n >= 1000) return '${(n / 1000).round()}k';
  return '$n';
}

Map<String, String> get nivelesDePensamiento => {
  'low': tr('bajo', 'low'),
  'medium': tr('medio', 'medium'),
  'high': tr('alto', 'high'),
  'xhigh': tr('muy alto', 'very high'),
  'max': tr('máximo', 'maximum'),
};

/// Una tarjeta de Jira tal como la guardó la PC (`/api/m/jira/cards`). Solo lectura: el celular no escribe en Jira.
class TarjetaJira {
  TarjetaJira({
    required this.clave,
    required this.titulo,
    required this.estado,
    required this.categoria,
    required this.prioridad,
    required this.tipo,
    required this.proyecto,
    required this.url,
    this.actualizada = 0,
    this.cambioEstado = 0,
  });

  final String clave;
  final String titulo;
  final String estado;

  /// `todo`, `doing` o `done`: la columna del tablero de la PC.
  final String categoria;
  final String prioridad;
  final String tipo;
  final String proyecto;
  final String url;

  /// Última actualización, en milisegundos. Sirve para ordenar las que más esperan.
  final int actualizada;

  /// Último cambio de estado, en milisegundos (0 si la PC no lo informó). Distingue la tarjeta que llegó hace un rato de la
  /// que quedó olvidada días.
  final int cambioEstado;

  factory TarjetaJira.desde(Map<String, dynamic> j) => TarjetaJira(
    clave: j['key'] as String? ?? '',
    titulo: j['summary'] as String? ?? '',
    estado: j['status'] as String? ?? '',
    categoria: j['category'] as String? ?? 'todo',
    prioridad: j['priority'] as String? ?? '',
    tipo: j['type'] as String? ?? '',
    proyecto: j['projectName'] as String? ?? (j['project'] as String? ?? ''),
    url: j['url'] as String? ?? '',
    actualizada: (j['updated'] as num?)?.toInt() ?? 0,
    cambioEstado: (j['statusChanged'] as num?)?.toInt() ?? 0,
  );
}

/// Las tarjetas de una cuenta de Jira. `traidoAl` es 0 si la PC todavía no las consultó.
class TableroJira {
  TableroJira({
    required this.cuenta,
    required this.nombre,
    required this.color,
    required this.tarjetas,
    required this.traidoAl,
  });

  final String cuenta;
  final String nombre;
  final String color;
  final List<TarjetaJira> tarjetas;
  final int traidoAl;

  factory TableroJira.desde(Map<String, dynamic> j) => TableroJira(
    cuenta: j['account'] as String? ?? '',
    nombre: j['name'] as String? ?? '',
    color: j['color'] as String? ?? '',
    tarjetas: [
      for (final x in (j['issues'] as List? ?? const []))
        if (x is Map) TarjetaJira.desde(x.cast<String, dynamic>()),
    ],
    traidoAl: (j['fetchedAt'] as num?)?.toInt() ?? 0,
  );
}

/// Una novedad de Jira: te asignaron, cambió de estado, te sacaron una tarjeta o te mencionaron en un comentario.
class AvisoJira {
  AvisoJira({
    required this.id,
    required this.cuenta,
    this.cuentaId = '',
    required this.tipo,
    required this.clave,
    required this.titulo,
    required this.desde,
    required this.hasta,
    required this.url,
    required this.visto,
  });

  final String id;
  final String cuenta;

  /// Id de la cuenta en la PC: con él se pide el contenido de la tarjeta (`cuenta` es solo el nombre para mostrar).
  final String cuentaId;

  /// `assigned`, `status`, `removed` o `mention`.
  final String tipo;
  final String clave;
  final String titulo;
  final String desde;
  final String hasta;
  final String url;
  final bool visto;

  /// Para `mention`, `desde` es quien escribió el comentario y `hasta`, un extracto.
  String get texto => tipo == 'status'
      ? tr(
          '$clave pasó de «$desde» a «$hasta»',
          '$clave moved from “$desde” to “$hasta”',
        )
      : tipo == 'mention'
      ? tr(
          '${desde.isEmpty ? 'Alguien' : desde} te mencionó en $clave',
          '${desde.isEmpty ? 'Someone' : desde} mentioned you in $clave',
        )
      : tipo == 'removed'
      ? tr('Te sacaron $clave', '$clave was unassigned from you')
      : tr('Te asignaron $clave', '$clave was assigned to you');

  factory AvisoJira.desde(Map<String, dynamic> j) => AvisoJira(
    id: j['id'] as String? ?? '',
    cuenta: j['accountName'] as String? ?? '',
    cuentaId: j['account'] as String? ?? '',
    tipo: j['kind'] as String? ?? 'assigned',
    clave: j['key'] as String? ?? '',
    titulo: j['summary'] as String? ?? '',
    desde: j['from'] as String? ?? '',
    hasta: j['to'] as String? ?? '',
    url: j['url'] as String? ?? '',
    visto: j['seen'] as bool? ?? false,
  );
}

/// Un skill o comando que la sesión puede invocar con «/» (`/api/m/commands`).
class Comando {
  const Comando({
    required this.nombre,
    this.descripcion = '',
    this.pista = '',
    this.tipo = '',
  });

  final String nombre;
  final String descripcion;

  /// Cómo se escriben sus argumentos (`argument-hint`), si los tiene.
  final String pista;

  /// De dónde viene: «claude», «skill · cuenta», «comando · proyecto»…
  final String tipo;

  factory Comando.desde(Map<String, dynamic> j) => Comando(
    nombre: j['name'] as String? ?? '',
    descripcion: j['desc'] as String? ?? '',
    pista: j['hint'] as String? ?? '',
    tipo: j['kind'] as String? ?? '',
  );
}

/// Los comandos que valen para lo que se lleva escrito. Primero los que empiezan igual, después los que lo contienen
/// y al final los que lo mencionan solo en la descripción; con la consulta vacía salen todos, en el orden que vinieron.
List<Comando> filtrarComandos(List<Comando> todos, String consulta) {
  final q = consulta.trim().replaceFirst(RegExp(r'^/'), '').toLowerCase();
  if (q.isEmpty) return todos;
  int rango(Comando c) {
    final n = c.nombre.toLowerCase();
    if (n.startsWith(q)) return 0;
    if (n.contains(q)) return 1;
    if (c.descripcion.toLowerCase().contains(q)) return 2;
    return 9;
  }

  final con = todos.where((c) => rango(c) < 9).toList();
  con.sort((a, b) {
    final r = rango(a).compareTo(rango(b));
    return r != 0
        ? r
        : a.nombre.toLowerCase().compareTo(b.nombre.toLowerCase());
  });
  return con;
}
