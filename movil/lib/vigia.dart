import 'idioma.dart';
import 'modelos.dart';
import 'preferencias.dart';
import 'textos.dart';

enum TipoAviso { permiso, pregunta, espera, termino, retirar }

/// Un aviso a mostrar (o, con [TipoAviso.retirar], uno a sacar porque ya no corresponde).
class Aviso {
  const Aviso(
    this.tipo,
    this.sesion, {
    this.titulo = '',
    this.cuerpo = '',
    this.permiso,
  });

  final TipoAviso tipo;
  final String sesion;
  final String titulo;
  final String cuerpo;

  /// Id del permiso, para que los botones del aviso sepan qué decidir.
  final String? permiso;

  /// Los avisos de permiso y pregunta se muestran siempre; el resto se pueden silenciar de noche.
  bool get urgente => tipo == TipoAviso.permiso || tipo == TipoAviso.pregunta;
}

/// Compara cada foto que llega de la PC con la anterior y decide qué hay que avisar. No sabe nada de Android: recibe
/// estado y permisos, devuelve avisos. Así se prueba sin teléfono y el servicio solo muestra lo que esto decide.
///
/// La primera foto solo fija el punto de partida: sin eso, abrir la app con una sesión ya esperando avisaría de algo viejo.
class Vigia {
  final _estados = <String, String>{};
  final _permisosVistos = <String, String>{}; // id de permiso → sesión
  bool _hayBase = false;

  /// Sesiones que terminaron sin que las vieras (para el resumen del aviso fijo).
  final sinVer = <String>{};

  bool get hayBase => _hayBase;

  /// Las sesiones de Claude que no son orquestadores: las terminales y los orquestadores no avisan (los orquestadores
  /// tienen su propia pestaña, todavía en desarrollo).
  static Iterable<Sesion> _vigiladas(Estado e) =>
      e.sesiones.where((s) => s.tipo == 'claude' && !s.esOrquestador);

  List<Aviso> comparar(
    Estado estado,
    List<Permiso> permisos,
    Preferencias pref, {
    DateTime? ahora,
  }) {
    final nombre = {for (final s in estado.sesiones) s.id: s.rotulo};
    final avisos = <Aviso>[];
    final silencio = pref.enSilencio(ahora ?? DateTime.now());
    final conPermiso = {for (final p in permisos) p.sesion};

    // Permisos nuevos y permisos que dejaron de estar pendientes.
    final actuales = {for (final p in permisos) p.id: p.sesion};
    if (_hayBase) {
      for (final p in permisos) {
        if (_permisosVistos.containsKey(p.id) || !pref.permisos) continue;
        final quien = nombre[p.sesion] ?? T.sesionSinNombre;
        avisos.add(
          p.esPregunta
              ? Aviso(
                  TipoAviso.pregunta,
                  p.sesion,
                  titulo: T.avisoPregunta(quien),
                  cuerpo: p.resumen,
                )
              : Aviso(
                  TipoAviso.permiso,
                  p.sesion,
                  titulo: T.avisoPermiso(quien),
                  cuerpo: '${p.herramienta}: ${p.resumen}',
                  permiso: p.id,
                ),
        );
      }
      for (final e in _permisosVistos.entries) {
        if (!actuales.containsKey(e.key)) {
          avisos.add(Aviso(TipoAviso.retirar, e.value));
        }
      }
    }
    _permisosVistos
      ..clear()
      ..addAll(actuales);

    // Cambios de estado de cada sesión.
    final ahoraEstados = <String, String>{};
    for (final s in _vigiladas(estado)) {
      ahoraEstados[s.id] = s.estado;
      final antes = _estados[s.id];
      if (!_hayBase || antes == null || antes == s.estado) continue;
      if (s.estado == 'working') {
        sinVer.remove(s.id);
        if (!conPermiso.contains(s.id)) {
          avisos.add(Aviso(TipoAviso.retirar, s.id));
        }
      } else if (s.estado == 'attention' &&
          !conPermiso.contains(s.id) &&
          pref.sesionTermino &&
          !silencio) {
        // Un permiso ya avisó por su cuenta: no se repite como «te necesita».
        avisos.add(
          Aviso(
            TipoAviso.espera,
            s.id,
            titulo: T.avisoEspera(s.rotulo),
            cuerpo: s.detalle,
          ),
        );
      } else if (s.estado == 'idle' && antes == 'working') {
        sinVer.add(s.id);
        if (pref.sesionTermino && !silencio) {
          avisos.add(
            Aviso(
              TipoAviso.termino,
              s.id,
              titulo: T.avisoTermino(s.rotulo),
              cuerpo: s.detalle,
            ),
          );
        }
      }
    }
    // Una sesión cerrada ya no cuenta ni como pendiente.
    sinVer.removeWhere((id) => !ahoraEstados.containsKey(id));
    for (final id in _estados.keys) {
      if (!ahoraEstados.containsKey(id)) {
        avisos.add(Aviso(TipoAviso.retirar, id));
      }
    }
    _estados
      ..clear()
      ..addAll(ahoraEstados);
    _hayBase = true;
    return avisos;
  }

  /// Texto del aviso fijo («Siguiendo tus sesiones»): un resumen en la primera línea y una línea por sesión con novedades.
  String resumen(Estado estado, List<Permiso> permisos) {
    final vig = _vigiladas(estado).toList();
    final piden = {for (final p in permisos) p.sesion};
    final necesitan = [
      for (final s in vig)
        if (piden.contains(s.id) || s.estado == 'attention') s,
    ];
    final trabajando = [
      for (final s in vig)
        if (s.estado == 'working' && !necesitan.contains(s)) s,
    ];
    final fin = [
      for (final s in vig)
        if (sinVer.contains(s.id) && !necesitan.contains(s)) s,
    ];
    final n = vig.length;
    final partes = [
      tr(
        '$n ${n == 1 ? 'sesión' : 'sesiones'}',
        '$n ${n == 1 ? 'session' : 'sessions'}',
      ),
      if (necesitan.isNotEmpty)
        tr(
          '${necesitan.length} ${necesitan.length == 1 ? 'te necesita' : 'te necesitan'}',
          '${necesitan.length} ${necesitan.length == 1 ? 'needs you' : 'need you'}',
        ),
      if (trabajando.isNotEmpty)
        tr('${trabajando.length} trabajando', '${trabajando.length} working'),
      if (fin.isNotEmpty)
        tr(
          '${fin.length} ${fin.length == 1 ? 'terminó' : 'terminaron'} sin ver',
          '${fin.length} finished, not seen',
        ),
    ];
    if (partes.length == 1) partes.add(tr('sin novedades', 'nothing new'));
    final lineas = [
      for (final s in necesitan)
        tr('• ${s.rotulo} · te necesita', '• ${s.rotulo} · needs you'),
      for (final s in fin)
        tr('• ${s.rotulo} · terminó', '• ${s.rotulo} · finished'),
      for (final s in trabajando)
        tr('• ${s.rotulo} · trabajando', '• ${s.rotulo} · working'),
    ];
    return [partes.join(' · '), ...lineas.take(6)].join('\n');
  }
}
