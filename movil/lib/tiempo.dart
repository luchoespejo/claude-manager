/// «hace 2 días», «hace 5 min»: tiempo relativo corto para listas. `ahora` se puede fijar para probar.
String hace(int segundosDesde1970, {DateTime? ahora}) {
  final t = DateTime.fromMillisecondsSinceEpoch(segundosDesde1970 * 1000);
  final d = (ahora ?? DateTime.now()).difference(t);
  if (d.inMinutes < 1) return 'hace un momento';
  if (d.inMinutes < 60) return 'hace ${d.inMinutes} min';
  if (d.inHours < 24) return 'hace ${d.inHours} h';
  if (d.inDays == 1) return 'ayer';
  if (d.inDays < 30) return 'hace ${d.inDays} días';
  if (d.inDays < 365) return 'hace ${d.inDays ~/ 30} meses';
  return 'hace ${d.inDays ~/ 365} años';
}
