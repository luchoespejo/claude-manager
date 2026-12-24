/// El panel de sprint de Jira tal como lo arma la PC (`GET /api/m/jira/sprints`). Acá solo se lee y se hacen las cuentas
/// de tiempo que dependen de «hoy»; los conteos y el reparto vienen calculados del servidor, así que la PC y el celular
/// muestran los mismos números.
library;

import 'idioma.dart';

const _dia = Duration.millisecondsPerDay;

class DiaSprint {
  const DiaSprint({
    required this.dia,
    required this.cerradas,
    required this.restantes,
  });

  final int dia;
  final int cerradas;
  final int restantes;

  factory DiaSprint.desde(Map<String, dynamic> j) => DiaSprint(
    dia: (j['day'] as num?)?.toInt() ?? 0,
    cerradas: (j['closed'] as num?)?.toInt() ?? 0,
    restantes: (j['remaining'] as num?)?.toInt() ?? 0,
  );
}

class GrupoSprint {
  const GrupoSprint({
    required this.nombre,
    required this.porHacer,
    required this.enCurso,
    required this.hechas,
  });

  final String nombre;
  final int porHacer;
  final int enCurso;
  final int hechas;

  int get total => porHacer + enCurso + hechas;

  factory GrupoSprint.desde(Map<String, dynamic> j) => GrupoSprint(
    nombre: j['name'] as String? ?? '',
    porHacer: (j['todo'] as num?)?.toInt() ?? 0,
    enCurso: (j['doing'] as num?)?.toInt() ?? 0,
    hechas: (j['done'] as num?)?.toInt() ?? 0,
  );
}

/// Una tarjeta que merece mirarse: en curso sin cambios hace días, o sin nadie asignado.
class TarjetaAMirar {
  const TarjetaAMirar({
    required this.clave,
    required this.titulo,
    required this.estado,
    required this.quieta,
    required this.dias,
  });

  final String clave;
  final String titulo;
  final String estado;

  /// `true`: en curso y sin cambios hace `dias`. `false`: sin asignar.
  final bool quieta;
  final int dias;

  factory TarjetaAMirar.desde(Map<String, dynamic> j) => TarjetaAMirar(
    clave: j['key'] as String? ?? '',
    titulo: j['summary'] as String? ?? '',
    estado: j['status'] as String? ?? '',
    quieta: j['reason'] == 'stalled',
    dias: (j['days'] as num?)?.toInt() ?? 0,
  );
}

class SprintVista {
  const SprintVista({
    required this.cuenta,
    required this.nombre,
    required this.inicio,
    required this.fin,
    required this.objetivo,
    required this.ahora,
    required this.conSubtareas,
    required this.total,
    required this.porHacer,
    required this.enCurso,
    required this.hechas,
    required this.canceladas,
    required this.puntos,
    required this.puntosHechos,
    required this.conPuntos,
    required this.sinAsignar,
    required this.cerradasSemana,
    required this.cerradasAntes,
    required this.dias,
    required this.personas,
    required this.modulos,
    required this.mirar,
  });

  final String cuenta;
  final String nombre;

  /// Milisegundos; 0 si Jira no cargó las fechas.
  final int inicio;
  final int fin;
  final String objetivo;
  final int ahora;
  final bool conSubtareas;

  /// Sin las canceladas, que no son avance.
  final int total;
  final int porHacer;
  final int enCurso;
  final int hechas;
  final int canceladas;
  final double puntos;
  final double puntosHechos;
  final int conPuntos;
  final int sinAsignar;
  final int cerradasSemana;
  final int cerradasAntes;
  final List<DiaSprint> dias;
  final List<GrupoSprint> personas;
  final List<GrupoSprint> modulos;
  final List<TarjetaAMirar> mirar;

  factory SprintVista.desde(Map<String, dynamic> j) {
    Map<String, dynamic> m(String k) =>
        (j[k] as Map?)?.cast<String, dynamic>() ?? const {};
    List<T> lista<T>(String k, T Function(Map<String, dynamic>) f) => [
      for (final x in (j[k] as List? ?? const []))
        if (x is Map) f(x.cast<String, dynamic>()),
    ];
    final sp = m('sprint'), c = m('counts'), p = m('points');
    return SprintVista(
      cuenta: j['account'] as String? ?? '',
      nombre: sp['name'] as String? ?? '',
      inicio: (sp['start'] as num?)?.toInt() ?? 0,
      fin: (sp['end'] as num?)?.toInt() ?? 0,
      objetivo: sp['goal'] as String? ?? '',
      ahora: (j['now'] as num?)?.toInt() ?? 0,
      conSubtareas: j['subtasks'] as bool? ?? true,
      total: (j['total'] as num?)?.toInt() ?? 0,
      porHacer: (c['todo'] as num?)?.toInt() ?? 0,
      enCurso: (c['doing'] as num?)?.toInt() ?? 0,
      hechas: (c['done'] as num?)?.toInt() ?? 0,
      canceladas: (c['cancelled'] as num?)?.toInt() ?? 0,
      puntos: (p['total'] as num?)?.toDouble() ?? 0,
      puntosHechos: (p['done'] as num?)?.toDouble() ?? 0,
      conPuntos: (p['rated'] as num?)?.toInt() ?? 0,
      sinAsignar: (j['unassigned'] as num?)?.toInt() ?? 0,
      cerradasSemana: (j['closedWeek'] as num?)?.toInt() ?? 0,
      cerradasAntes: (j['closedBefore'] as num?)?.toInt() ?? 0,
      dias: lista('days', DiaSprint.desde),
      personas: lista('byPerson', GrupoSprint.desde),
      modulos: lista('byModule', GrupoSprint.desde),
      mirar: lista('watch', TarjetaAMirar.desde),
    );
  }

  bool get tieneFechas => inicio > 0 && fin > inicio;

  /// Días que dura el sprint.
  int get duracion => tieneFechas ? ((fin - inicio) / _dia).round() : 0;

  /// Días que pasaron desde el inicio, sin pasarse de la duración.
  int get transcurridos =>
      tieneFechas ? ((ahora - inicio) / _dia).floor().clamp(0, duracion) : 0;

  /// Días que pasaron del plazo; 0 si todavía está en fecha.
  int get vencidoHace =>
      tieneFechas && ahora > fin ? ((ahora - fin) / _dia).ceil() : 0;

  /// Días que quedan hasta el fin; 0 si ya venció o termina hoy.
  int get quedan => tieneFechas && vencidoHace == 0
      ? ((fin - ahora) / _dia).ceil().clamp(0, duracion)
      : 0;

  /// Porcentaje de tiempo pasado (0 a 100).
  int get pctTiempo => tieneFechas
      ? (100 * (ahora - inicio) / (fin - inicio)).round().clamp(0, 100)
      : 0;

  int get pctTrabajo => total == 0 ? 0 : (100 * hechas / total).round();
  int get restantes => total - hechas;

  /// Cerradas por día hasta hoy: sirve de ritmo para proyectar.
  double get ritmo {
    final idx = dias.length - 1;
    return idx > 0 ? hechas / idx : hechas.toDouble();
  }

  /// Cuántas por día hay que cerrar para llegar; `null` si el plazo ya pasó.
  double? get ritmoNecesario =>
      vencidoHace > 0 ? null : restantes / (quedan < 1 ? 1 : quedan);

  /// Cuántas quedarían sin cerrar al final si se sigue a este ritmo.
  int get proyectadas {
    if (vencidoHace > 0) return restantes;
    final idx = dias.isEmpty ? 0 : dias.length - 1;
    final faltan = (duracion - idx).clamp(0, 1 << 20);
    final p = (restantes - ritmo * faltan).round();
    return p < 0 ? 0 : p;
  }

  /// La frase de «tiempo contra trabajo».
  String get mensaje {
    if (total == 0) {
      return tr('El sprint no tiene tarjetas.', 'The sprint has no issues.');
    }
    if (restantes == 0) return tr('Todo cerrado.', 'Everything is closed.');
    if (vencidoHace > 0) {
      return tr(
        'El sprint venció y quedan $restantes sin cerrar.',
        'The sprint is over and $restantes are still open.',
      );
    }
    final brecha = pctTiempo - pctTrabajo;
    if (brecha > 10) {
      final dia = (restantes / (quedan < 1 ? 1 : quedan)).ceil();
      return tr(
        'Va por detrás del tiempo: $brecha puntos de diferencia. '
            'Para llegar hay que cerrar unas $dia por día.',
        'Behind schedule by $brecha points. '
            'To make it, about $dia have to be closed per day.',
      );
    }
    if (brecha < -10) {
      return tr('Va más adelantado que el tiempo.', 'Ahead of schedule.');
    }
    return tr('Va al ritmo del tiempo.', 'On schedule.');
  }

  bool get atrasado =>
      restantes > 0 && (vencidoHace > 0 || pctTiempo - pctTrabajo > 10);
}
