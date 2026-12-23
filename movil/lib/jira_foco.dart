import 'modelos.dart';

/// Cómo se ordenan las tarjetas de Jira en el celular: por lo que importa hoy y no por columna del tablero. La misma lógica
/// que «Mi foco» de la PC. Cada tarjeta cae en una sola sección, en este orden: Hecho, Trabajando, Prioridad alta, Para
/// probar, Por hacer.
enum SeccionFoco { trabajando, prioridad, probar, porHacer, hecho }

/// 0 = máxima, 1 = alta, 2 = media (o sin dato), 3 = baja. Jira puede estar en inglés o en español.
int prioridadJira(TarjetaJira t) {
  final p = t.prioridad.toLowerCase();
  if (RegExp(r'highest|blocker|critical|más alta|mas alta|muy alta|crítica')
      .hasMatch(p)) {
    return 0;
  }
  if (RegExp(r'high|alta').hasMatch(p)) {
    return 1;
  }
  if (RegExp(r'low|baja').hasMatch(p)) {
    return 3;
  }
  return 2;
}

bool enPruebas(TarjetaJira t) =>
    t.categoria == 'doing' &&
    RegExp(r'prueba|test|\bqa\b', caseSensitive: false).hasMatch(t.estado);

Map<SeccionFoco, List<TarjetaJira>> agruparFoco(List<TarjetaJira> tarjetas) {
  final r = {for (final s in SeccionFoco.values) s: <TarjetaJira>[]};
  for (final t in tarjetas) {
    if (t.categoria == 'done') {
      r[SeccionFoco.hecho]!.add(t);
    } else if (t.categoria == 'doing' && !enPruebas(t)) {
      r[SeccionFoco.trabajando]!.add(t);
    } else if (prioridadJira(t) <= 1) {
      r[SeccionFoco.prioridad]!.add(t);
    } else if (enPruebas(t)) {
      r[SeccionFoco.probar]!.add(t);
    } else {
      r[SeccionFoco.porHacer]!.add(t);
    }
  }
  // Prioridad primero. Entre iguales, las que más esperan arriba en «Prioridad» y «Para probar»; en el resto, las recientes.
  for (final e in r.entries) {
    final espera =
        e.key == SeccionFoco.prioridad || e.key == SeccionFoco.probar;
    e.value.sort((a, b) {
      final p = prioridadJira(a).compareTo(prioridadJira(b));
      if (p != 0) return p;
      return espera
          ? a.actualizada.compareTo(b.actualizada)
          : b.actualizada.compareTo(a.actualizada);
    });
  }
  return r;
}

String? _prefijo(TarjetaJira t) {
  final m = RegExp(r'^([A-Za-zÁ-ú]{2,10})(?:-\d+\w*)?\s*[·:—–-]')
      .firstMatch(t.titulo);
  return m?.group(1)!.toUpperCase();
}

/// El módulo sale del prefijo del título («CIR-06 · …», «CLI · …»): Jira no lo trae. Los sin prefijo o de uno solo van a
/// «otros», que queda último.
List<MapEntry<String, List<TarjetaJira>>> porModulo(List<TarjetaJira> lista) {
  final cuenta = <String, int>{};
  for (final t in lista) {
    final m = _prefijo(t);
    if (m != null) cuenta[m] = (cuenta[m] ?? 0) + 1;
  }
  final g = <String, List<TarjetaJira>>{};
  for (final t in lista) {
    final m = _prefijo(t);
    (g[m != null && cuenta[m]! > 1 ? m : 'otros'] ??= []).add(t);
  }
  final r = g.entries.toList()
    ..sort((a, b) {
      if ((a.key == 'otros') != (b.key == 'otros')) {
        return a.key == 'otros' ? 1 : -1;
      }
      return b.value.length.compareTo(a.value.length);
    });
  return r;
}
