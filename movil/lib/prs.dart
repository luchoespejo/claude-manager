/// La bandeja de pull requests tal como la manda la PC (`GET /api/m/prs`): los PRs de los repos que se ven, con las marcas
/// de en qué pestaña aparece cada uno, y los revisores guardados en la PC para lanzar una revisión.
library;

import 'package:flutter/foundation.dart';
import 'package:shared_preferences/shared_preferences.dart';

import 'idioma.dart';

/// Un revisor de la PC: nombre, skill y cuenta sugerida. El rol (el prompt) se queda en la PC: el servidor arma el mensaje.
class RevisorPr {
  const RevisorPr({required this.nombre, this.skill = '', this.cuenta = ''});

  final String nombre;
  final String skill;
  final String cuenta;

  factory RevisorPr.desde(Map<String, dynamic> j) => RevisorPr(
    nombre: (j['name'] ?? '') as String,
    skill: (j['skill'] ?? '') as String,
    cuenta: (j['profile'] ?? '') as String,
  );
}

/// Alguien de GitHub que revisa: `estado` es pending, approved, changes, commented o dismissed.
class PersonaPr {
  const PersonaPr(this.login, this.estado);

  final String login;
  final String estado;
}

class Pr {
  const Pr({
    required this.repo,
    required this.numero,
    required this.titulo,
    required this.url,
    required this.autor,
    required this.head,
    required this.base,
    this.borrador = false,
    this.revision = '',
    this.checks = 'none',
    this.mergeable = 'unknown',
    this.adiciones = 0,
    this.borrados = 0,
    this.actualizado,
    this.revisores = const [],
    this.paraRevisar = false,
    this.asignado = false,
    this.mio = false,
  });

  /// dueño/nombre.
  final String repo;
  final int numero;
  final String titulo;
  final String url;
  final String autor;
  final String head;
  final String base;
  final bool borrador;

  /// approved, changes, required o vacío (sin decisión).
  final String revision;

  /// success, failure, pending o none.
  final String checks;

  /// yes, conflicts o unknown (GitHub todavía lo calcula).
  final String mergeable;
  final int adiciones;
  final int borrados;
  final DateTime? actualizado;
  final List<PersonaPr> revisores;
  final bool paraRevisar;
  final bool asignado;
  final bool mio;

  String get dueno => repo.split('/').first;
  String get nombreRepo => repo.split('/').last;

  /// La ruta del PR para el celular, con cada parte codificada.
  String get ruta =>
      '/api/m/prs/${Uri.encodeComponent(dueno)}/${Uri.encodeComponent(nombreRepo)}/$numero';

  factory Pr.desde(Map<String, dynamic> j) => Pr(
    repo: (j['repo'] ?? '') as String,
    numero: (j['number'] ?? 0) as int,
    titulo: (j['title'] ?? '') as String,
    url: (j['url'] ?? '') as String,
    autor: (j['author'] ?? '') as String,
    head: (j['head'] ?? '') as String,
    base: (j['base'] ?? '') as String,
    borrador: j['draft'] == true,
    revision: (j['review'] ?? '') as String,
    checks: (j['checks'] ?? 'none') as String,
    mergeable: (j['mergeable'] ?? 'unknown') as String,
    adiciones: (j['additions'] ?? 0) as int,
    borrados: (j['deletions'] ?? 0) as int,
    actualizado: DateTime.tryParse((j['updated'] ?? '') as String),
    revisores: [
      for (final r in (j['reviewers'] as List?) ?? const [])
        if (r is Map<String, dynamic> && r['team'] != true)
          PersonaPr((r['login'] ?? '') as String, (r['state'] ?? '') as String),
    ],
    paraRevisar: j['toReview'] == true,
    asignado: j['assigned'] == true,
    mio: j['mine'] == true,
  );
}

/// Las pestañas de la bandeja, en el orden en que se muestran. Un mismo PR puede estar en varias.
enum FiltroPr { revisar, asignados, mios, todos }

class BandejaPr {
  const BandejaPr({
    this.prs = const [],
    this.revisores = const [],
    this.error = '',
    this.truncada = false,
    this.at = 0,
  });

  final List<Pr> prs;
  final List<RevisorPr> revisores;
  final String error;
  final bool truncada;

  /// Cuándo la armó la PC, en milisegundos.
  final int at;

  factory BandejaPr.desde(Map<String, dynamic> j) => BandejaPr(
    prs: [
      for (final p in (j['prs'] as List?) ?? const [])
        if (p is Map<String, dynamic>) Pr.desde(p),
    ],
    revisores: [
      for (final r in (j['reviewers'] as List?) ?? const [])
        if (r is Map<String, dynamic>) RevisorPr.desde(r),
    ],
    error: (j['error'] ?? '') as String,
    truncada: j['truncated'] == true,
    at: (j['at'] ?? 0) as int,
  );

  List<Pr> de(FiltroPr f) => switch (f) {
    FiltroPr.revisar => prs.where((p) => p.paraRevisar).toList(),
    FiltroPr.asignados => prs.where((p) => p.asignado).toList(),
    FiltroPr.mios => prs.where((p) => p.mio).toList(),
    FiltroPr.todos => prs,
  };
}

/// Lo que se le pide a la PC al abrir una sesión que revise un PR: cuál y con qué revisor.
class PedidoRevision {
  const PedidoRevision({required this.pr, required this.revisor});

  final Pr pr;
  final RevisorPr revisor;
}

/// Qué se puede hacer con un merge. `bloqueo` (borrador o conflictos) no deja seguir; los avisos se muestran y dejan
/// seguir: GitHub igual aplica sus reglas de rama.
({String? bloqueo, List<String> avisos}) chequeoMerge(Pr p) {
  if (p.borrador) {
    return (
      bloqueo: tr(
        'Es un borrador: pasalo a listo en GitHub antes de mergear.',
        'It\'s a draft: mark it as ready on GitHub before merging.',
      ),
      avisos: const [],
    );
  }
  if (p.mergeable == 'conflicts') {
    return (
      bloqueo: tr(
        'Tiene conflictos con ${p.base}: hay que resolverlos antes.',
        'It has conflicts with ${p.base}: resolve them first.',
      ),
      avisos: const [],
    );
  }
  return (
    bloqueo: null,
    avisos: [
      if (p.checks == 'failure')
        tr('Hay checks que fallan.', 'Some checks are failing.'),
      if (p.checks == 'pending')
        tr('Hay checks que todavía corren.', 'Some checks are still running.'),
      if (p.revision != 'approved')
        tr('Todavía no tiene una aprobación.', 'It hasn\'t been approved yet.'),
      if (p.mergeable == 'unknown')
        tr(
          'GitHub todavía está calculando si se puede mergear.',
          'GitHub is still working out whether it can be merged.',
        ),
    ],
  );
}

/// Los repos que el celular no muestra en PRs. Se eligen solo en el teléfono y se aplican encima de lo que ya filtra la PC,
/// así la PC puede seguir viendo todo. Un repo nuevo aparece hasta que se lo destilda.
class ReposPr {
  static const _clave = 'prs_repos_ocultos';

  /// La pantalla de PRs la escucha: elegir repos en Ajustes se ve al volver, sin recargar nada.
  static final ocultos = ValueNotifier<Set<String>>(<String>{});

  static Future<void> leer() async {
    try {
      final p = await SharedPreferences.getInstance();
      ocultos.value = {...?p.getStringList(_clave)};
    } catch (_) {
      // sin preferencias guardadas se ve todo
    }
  }

  static Future<void> guardar(Set<String> repos) async {
    ocultos.value = {...repos};
    try {
      final p = await SharedPreferences.getInstance();
      await p.setStringList(_clave, repos.toList()..sort());
    } catch (_) {
      // si no se pudo guardar, vale hasta cerrar la app
    }
  }
}

/// Los PRs de un repo, para la lista agrupada.
class GrupoPr {
  const GrupoPr(this.repo, this.prs);

  final String repo;
  final List<Pr> prs;

  String get dueno => repo.split('/').first;
  String get nombre => repo.split('/').last;
}

/// Agrupa por repo, sin los ocultos. Primero el repo con el cambio más reciente, que es el que más probablemente importa.
List<GrupoPr> agruparPorRepo(List<Pr> prs, Set<String> ocultos) {
  final por = <String, List<Pr>>{};
  for (final p in prs) {
    if (!ocultos.contains(p.repo)) por.putIfAbsent(p.repo, () => []).add(p);
  }
  int ultimo(List<Pr> l) => l
      .map((p) => p.actualizado?.millisecondsSinceEpoch ?? 0)
      .fold(0, (a, b) => a > b ? a : b);
  final grupos = [for (final e in por.entries) GrupoPr(e.key, e.value)];
  grupos.sort((a, b) {
    final c = ultimo(b.prs).compareTo(ultimo(a.prs));
    return c != 0 ? c : a.repo.compareTo(b.repo);
  });
  return grupos;
}
