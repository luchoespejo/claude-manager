import 'dart:async';
import 'dart:convert';

import 'package:flutter/foundation.dart';

import 'api.dart';
import 'guardado.dart';
import 'idioma.dart';
import 'modelos.dart';
import 'modelos_orq.dart';
import 'registro.dart';
import 'textos.dart';
import 'version.dart';

/// La persona no se identificó cuando la app se lo pidió (huella): no es un error, simplemente no se aprueba.
class SinConfirmar implements Exception {
  const SinConfirmar();
}

/// Lo que ve la app de la PC: estado y permisos pendientes. Se mantiene al día solo: escucha los avisos del servidor
/// y, cuando algo cambia, vuelve a pedir. Si la conexión se corta, reintenta con espera creciente.
class Controlador extends ChangeNotifier {
  Controlador(
    this.api, {
    this.esperaBase = const Duration(seconds: 2),
    Guardado? guardado,
    this.cuentasCada = const Duration(seconds: 60),
    this.version = T.numeroVersion,
  }) : _guardado = guardado ?? GuardadoPrefs();

  final Api api;
  final Duration esperaBase;
  final Guardado _guardado;

  /// Las cuentas y el consumo cambian despacio: no hace falta pedirlos en cada aviso del servidor.
  final Duration cuentasCada;
  DateTime? _cuentasPedidasAl;

  /// La de esta app, y la publicada si es más nueva. La PC se la pregunta a GitHub y la guarda: acá solo se lee.
  final String version;
  String? versionNueva;
  String? _ultimoGuardado;

  /// Se consulta antes de aprobar algo (permiso o respuesta). Con huella activada pide identificarse; por defecto deja pasar.
  Future<bool> Function() confirmar = () async => true;

  Estado? estado;
  List<Permiso> permisos = const [];

  /// Cuentas de la PC y cuánto consumió cada una (por nombre de cuenta). Se piden junto con el estado, pero un fallo
  /// acá no marca «sin conexión»: son datos de apoyo.
  List<Cuenta> cuentas = const [];
  Map<String, ConsumoCuenta> consumo = const {};

  /// Jira, solo lectura: lo que la PC ya trajo. Un fallo acá tampoco marca «sin conexión» (puede que no haya cuentas).
  List<TableroJira> tableros = const [];
  List<AvisoJira> avisosJira = const [];
  int get avisosJiraSinVer => avisosJira.where((a) => !a.visto).length;

  /// Orquestadores con sus workers y runs (`/api/m/orch`). Un fallo acá tampoco marca «sin conexión»: un servidor que
  /// todavía no lo conoce simplemente no muestra orquestadores.
  List<Orq> orquestadores = const [];
  int get orqEsperanOk => orquestadores.fold(0, (n, o) => n + o.pendientes);

  /// Último error al hablar con la PC; null si la última vuelta salió bien. Sirve para mostrar «sin conexión».
  String? error;
  bool conectada = false;

  /// Se está mostrando lo último guardado y todavía no llegó nada nuevo (sin error): la pantalla lo avisa.
  bool get actualizando => estado != null && !conectada && error == null;

  bool _activo = false;
  bool _refrescando = false;
  bool _otraVez = false;
  StreamSubscription<void>? _sub;

  Future<void> iniciar() async {
    if (_activo) return;
    _activo = true;
    unawaited(_escuchar());
  }

  @override
  void dispose() {
    _activo = false;
    _sub?.cancel();
    super.dispose();
  }

  Future<void> _escuchar() async {
    await _restaurar();
    var intento = 0;
    while (_activo) {
      final fin = Completer<void>();
      final inicio = DateTime.now();
      try {
        // Los avisos se abren a la vez que el primer pedido: antes esperaban a que terminara, y con mala señal eso
        // eran varios segundos más hasta enterarse del siguiente cambio.
        _sub = api.eventos().listen(
          (_) => refrescar(),
          onError: (_) {
            if (!fin.isCompleted) fin.complete();
          },
          onDone: () {
            if (!fin.isCompleted) fin.complete();
          },
          cancelOnError: true,
        );
        await refrescar();
        await fin.future;
      } catch (e) {
        _marcarError(e);
      }
      if (!_activo) return;
      _marcarError(tr('Se cortó la conexión con la PC', 'The connection to the PC dropped'));
      // La espera solo vuelve a empezar de cero si la conexión aguantó un rato: si se cae enseguida cada vez (señal mala),
      // reintentar sin pausa gasta batería y datos en handshakes que no sirven.
      if (DateTime.now().difference(inicio) > const Duration(seconds: 10)) {
        intento = 0;
      }
      intento = intento < 5 ? intento + 1 : 5;
      await Future<void>.delayed(esperaBase * intento);
    }
  }

  /// Muestra lo último que se guardó mientras llega el estado nuevo. No pisa nada más fresco.
  Future<void> _restaurar() async {
    if (estado != null) return;
    final j = await _guardado.leer();
    if (j == null || estado != null || !_activo) return;
    try {
      estado = Estado.desde(j);
      notifyListeners();
    } catch (_) {
      // un guardado viejo o dañado se ignora
    }
  }

  /// Guarda lo que la app muestra, y solo si cambió desde la última vez. Sin `jobs` ni `runs`: son enormes y la app no los usa.
  void _recordar(Map<String, dynamic> e) {
    final foto = {
      'boot': e['boot'],
      'workspaces': e['workspaces'],
      'sessions': e['sessions'],
    };
    final texto = jsonEncode(foto);
    if (texto == _ultimoGuardado) return;
    _ultimoGuardado = texto;
    unawaited(_guardado.escribir(foto));
  }

  /// Borra lo guardado (al desvincular: ese teléfono ya no tiene que mostrar las sesiones de esa PC).
  Future<void> olvidar() => _guardado.borrar();

  void _marcarError(Object e) {
    // Solo cuando cambia: un corte sostenido reintenta cada pocos segundos y llenaría el registro de lo mismo.
    if (error != e.toString()) Registro.instancia.anotar(tr('Conexión: $e', 'Connection: $e'));
    error = e.toString();
    conectada = false;
    notifyListeners();
  }

  /// Vuelve a pedir estado y permisos. Si llega otro aviso mientras se está pidiendo, se repite una vez al terminar:
  /// así nunca quedan dos pedidos en paralelo ni se pierde el último cambio.
  Future<void> refrescar() async {
    if (_refrescando) {
      _otraVez = true;
      return;
    }
    _refrescando = true;
    try {
      do {
        _otraVez = false;
        // Todo a la vez: con la latencia de los datos móviles, pedir uno detrás de otro sumaba varios viajes.
        final ahora = DateTime.now();
        final conCuentas =
            _cuentasPedidasAl == null ||
            ahora.difference(_cuentasPedidasAl!) >= cuentasCada;
        if (conCuentas) _cuentasPedidasAl = ahora;
        final r = await Future.wait<Object?>([
          api.obtener(Api.rutaEstado),
          api.obtener('/api/permissions'),
          if (conCuentas) _refrescarCuentas(),
          _pedirJira(),
          _pedirOrq(),
        ]);
        final e = r[0] as Map<String, dynamic>;
        final p = r[1] as List;
        estado = Estado.desde(e);
        permisos = [for (final x in p) Permiso.desde(x as Map<String, dynamic>)]
          ..sort((a, b) => a.creado.compareTo(b.creado));
        error = null;
        conectada = true;
        _recordar(e);
        notifyListeners();
      } while (_otraVez);
    } catch (e) {
      _marcarError(e);
    } finally {
      _refrescando = false;
    }
  }

  /// El consumo y las cuentas se piden a la vez, y cada uno por su lado: si uno falla, el otro igual se actualiza y se
  /// queda con lo último que se supo del que falló.
  Future<void> _refrescarCuentas() =>
      Future.wait([_pedirConsumo(), _pedirCuentas(), _pedirVersion()]);

  Future<void> _pedirVersion() async {
    if (version.isEmpty) return;
    try {
      final v = await api.obtener('/api/version');
      final n = v is Map ? v['latest'] : null;
      if (n is String) versionNueva = versionMasNueva(n, version) ? n : null;
    } catch (_) {
      // se queda con lo último que se supo
    }
  }

  Future<void> _pedirConsumo() async {
    try {
      final u = await api.obtener('/api/usage');
      if (u is Map) {
        consumo = {
          for (final e in u.entries)
            if (e.value is Map)
              e.key as String: ConsumoCuenta.desde(
                (e.value as Map).cast<String, dynamic>(),
              ),
        };
      }
    } catch (_) {
      // se queda con lo último que se supo
    }
  }

  /// Tarjetas y avisos viven en el caché de la PC: pedirlos no consulta a Jira, así que se piden en cada vuelta.
  Future<void> _pedirJira() async {
    try {
      final r = await Future.wait<Object?>([
        api.obtener('/api/m/jira/cards'),
        api.obtener('/api/m/jira/events'),
      ]);
      final t = r[0], e = r[1];
      if (t is List) {
        tableros = [
          for (final x in t)
            if (x is Map) TableroJira.desde(x.cast<String, dynamic>()),
        ];
      }
      if (e is Map && e['events'] is List) {
        avisosJira = [
          for (final x in e['events'] as List)
            if (x is Map) AvisoJira.desde(x.cast<String, dynamic>()),
        ];
      }
    } catch (_) {
      // se queda con lo último que se supo
    }
  }

  Future<void> _pedirOrq() async {
    try {
      final o = await api.obtener('/api/m/orch');
      if (o is List) {
        orquestadores = [
          for (final x in o)
            if (x is Map) Orq.desde(x.cast<String, dynamic>()),
        ];
      }
    } catch (_) {
      // se queda con lo último que se supo
    }
  }

  Orq? orqPorId(String id) {
    for (final o in orquestadores) {
      if (o.id == id) return o;
    }
    return null;
  }

  /// Roles y límites de la plantilla para armar un orquestador nuevo.
  Future<BibliotecaOrq> bibliotecaOrq() async => BibliotecaOrq.desde(
    await api.obtener('/api/m/orch/library') as Map<String, dynamic>,
  );

  /// Contesta el pedido de permiso de un worker. `siempre` además recuerda el comando para este orquestador; solo se
  /// pasa con permitir. Permitir pide la huella si está activada; negar nunca, igual que con los permisos de sesión.
  Future<void> responderWorker(
    TrabajadorOrq w,
    AprobacionOrq a,
    bool permitir, {
    bool siempre = false,
  }) async {
    if (permitir && !await confirmar()) throw const SinConfirmar();
    try {
      await api.enviar('POST', '/api/jobs/${w.id}/answer', {
        'approval': a.id,
        'allow': permitir,
        if (permitir && siempre) 'always': true,
      });
    } on ApiError catch (e) {
      if (e.status != 404) rethrow; // ya se contestó en la PC
    }
    await refrescar();
  }

  /// Corta los workers en curso y le manda Esc al orquestador para que no lance otros.
  Future<int> pararOrq(String id) async {
    final j = await api.enviar('POST', '/api/orch/$id/stop') as Map<String, dynamic>?;
    await refrescar();
    return (j?['stopped'] as num?)?.toInt() ?? 0;
  }

  Future<void> cancelarWorker(String jobId) async {
    await api.enviar('POST', '/api/jobs/$jobId/cancel');
    await refrescar();
  }

  Future<void> descartarWorker(String jobId) async {
    await api.enviar('POST', '/api/jobs/$jobId/discard');
    await refrescar();
  }

  /// Une la rama del run a tu repo local. Pide la huella si está activada: es lo único que toca tu código.
  Future<void> aplicarRun(String runId) async {
    if (!await confirmar()) throw const SinConfirmar();
    await api.enviar('POST', '/api/runs/$runId/apply');
    await refrescar();
  }

  /// Deja el run como una rama del repo, con el nombre que se le dé (vacío = el automático). No toca tu rama ni tu
  /// código, así que no pide la huella. Devuelve el nombre final de la rama.
  Future<String> entregarRun(String runId, String nombre) async {
    final r = await api.enviar('POST', '/api/runs/$runId/deliver', {
      'name': nombre,
    });
    await refrescar();
    return (r is Map ? r['branch'] as String? : null) ?? nombre;
  }

  Future<void> descartarRun(String runId) async {
    await api.enviar('POST', '/api/runs/$runId/discard');
    await refrescar();
  }

  /// Borra el orquestador entero: corta sus workers, borra sus copias y ramas y cierra su sesión. `force` confirma que
  /// se pierde lo que no se aplicó; el servidor lo exige si hay trabajo sin aplicar.
  Future<void> borrarOrq(String id) async {
    await api.enviar('DELETE', '/api/sessions/$id?force=1');
    await refrescar();
  }

  Future<void> guardarLimites(String id, LimitesOrq l) async {
    await api.enviar('PUT', '/api/orch/$id/limits', l.aJson());
    await refrescar();
  }

  /// Marca todas las novedades de Jira como vistas. Solo cambia el estado en la PC, no escribe en Jira.
  Future<void> marcarJiraVistos() async {
    await api.enviar('POST', '/api/m/jira/seen', {'all': true});
    await _pedirJira();
    notifyListeners();
  }

  Future<void> _pedirCuentas() async {
    try {
      final p = await api.obtener('/api/profiles');
      if (p is List) {
        cuentas = [
          for (final x in p)
            if (x is Map) Cuenta.desde(x.cast<String, dynamic>()),
        ];
      }
    } catch (_) {
      // se queda con lo último que se supo
    }
  }

  /// Aprueba o rechaza un permiso. La fila desaparece enseguida; si el servidor dice que ya no estaba pendiente
  /// (se contestó en la PC), no es un error: solo se actualiza.
  Future<void> decidir(Permiso p, bool permitir) async {
    // Rechazar nunca pide huella: negarse no tiene riesgo.
    if (permitir && !await confirmar()) throw const SinConfirmar();
    await _resolver(p, {'decision': permitir ? 'allow' : 'deny'});
  }

  /// Contesta una pregunta de Claude: la respuesta de cada pregunta va por su texto, como la espera el servidor.
  Future<void> responder(Permiso p, Map<String, String> respuestas) async {
    if (!await confirmar()) throw const SinConfirmar();
    await _resolver(p, {'decision': 'allow', 'answers': respuestas});
  }

  Future<void> _resolver(Permiso p, Map<String, Object> cuerpo) async {
    final antes = permisos;
    permisos = [
      for (final x in permisos)
        if (x.id != p.id) x,
    ];
    notifyListeners();
    try {
      await api.enviar('POST', '/api/permissions/${p.id}', cuerpo);
    } on ApiError catch (e) {
      if (e.status != 404) {
        permisos = antes;
        notifyListeners();
        rethrow;
      }
    }
    await refrescar();
  }

  String? nombreDeSesion(String id) {
    for (final s in estado?.sesiones ?? const <Sesion>[]) {
      if (s.id == id) return s.rotulo;
    }
    return null;
  }

  String? nombreDeWorkspace(String id) {
    for (final w in estado?.workspaces ?? const <Workspace>[]) {
      if (w.id == id) return w.nombre;
    }
    return null;
  }

  Sesion? sesionPorId(String id) {
    for (final s in estado?.sesiones ?? const <Sesion>[]) {
      if (s.id == id) return s;
    }
    return null;
  }

  // ---- Acciones sobre una sesión. Todas vuelven a pedir el estado al terminar: lo que se ve es lo que dice la PC.

  Future<void> renombrar(String id, String nombre) async {
    await api.enviar('PATCH', '/api/sessions/$id', {'name': nombre});
    await refrescar();
  }

  Future<void> moverA(String id, String workspace) async {
    await api.enviar('PATCH', '/api/sessions/$id', {'workspace': workspace});
    await refrescar();
  }

  /// Reinicia el proceso de Claude; la conversación se retoma con `--resume`.
  Future<void> reiniciar(String id) async {
    await api.enviar('POST', '/api/sessions/$id/restart');
    await refrescar();
  }

  /// Abre una sesión nueva con una copia de la conversación; la original queda como estaba. Devuelve el id de la nueva.
  Future<String> bifurcar(String id) async {
    final j = await api.enviar(
      'POST',
      '/api/sessions/$id/fork',
    ) as Map<String, dynamic>;
    await refrescar();
    return j['id'] as String;
  }

  /// Qué hay en el worktree de la sesión, para decidir si se ofrece borrarlo. Null si no se pudo saber.
  Future<EstadoWorktree?> estadoWorktree(String id) async {
    try {
      final j = await api.obtener('/api/sessions/$id/worktree') as Map<String, dynamic>;
      return EstadoWorktree.desde(j);
    } catch (_) {
      return null;
    }
  }

  /// Cierra la sesión. Con [borrarWorktree] la PC borra también su worktree y su rama; si hay algo sin subir hace falta
  /// [forzar]. Devuelve el motivo si la sesión se cerró pero el worktree quedó, o null si todo salió como se pidió.
  Future<String?> cerrar(
    String id, {
    bool borrarWorktree = false,
    bool forzar = false,
  }) async {
    final q = borrarWorktree ? '?worktree=remove${forzar ? '&worktreeForce=1' : ''}' : '';
    final r = await api.enviar('DELETE', '/api/sessions/$id$q');
    await refrescar();
    if (r is Map && r['worktree'] == 'kept') return r['error'] as String? ?? '';
    return null;
  }
}
