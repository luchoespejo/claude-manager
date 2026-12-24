import 'idioma.dart';

/// «hace 2 días», «hace 5 min»: tiempo relativo corto para listas. `ahora` se puede fijar para probar.
String hace(int segundosDesde1970, {DateTime? ahora}) {
  final t = DateTime.fromMillisecondsSinceEpoch(segundosDesde1970 * 1000);
  final d = (ahora ?? DateTime.now()).difference(t);
  if (d.inMinutes < 1) return tr('hace un momento', 'just now');
  if (d.inMinutes < 60) {
    return tr('hace ${d.inMinutes} min', '${d.inMinutes} min ago');
  }
  if (d.inHours < 24) return tr('hace ${d.inHours} h', '${d.inHours} h ago');
  if (d.inDays == 1) return tr('ayer', 'yesterday');
  if (d.inDays < 30) return tr('hace ${d.inDays} días', '${d.inDays} days ago');
  if (d.inDays < 365) return _plural(d.inDays ~/ 30, 'mes', 'meses', 'month');
  return _plural(d.inDays ~/ 365, 'año', 'años', 'year');
}

String _plural(int n, String uno, String varios, String en) =>
    tr('hace $n ${n == 1 ? uno : varios}', '$n $en${n == 1 ? '' : 's'} ago');

/// Un decimal con la coma o el punto que use el idioma.
String decimal(double n) => n.toStringAsFixed(1).replaceAll('.', tr(',', '.'));
