/// Dónde se baja la app. Es fija a propósito: lo que contesta la PC solo dice el número, nunca adónde ir.
const paginaDescargas =
    'https://github.com/luchoespejo/claude-manager/releases/latest';

final _numero = RegExp(r'^v(\d+)\.(\d+)\.(\d+)(-.+)?$');

/// Si `otra` es posterior a `esta`. Sin número (compilada a mano) no hay con qué comparar y nunca lo es.
bool versionMasNueva(String otra, String esta) {
  final o = _numero.firstMatch(otra), e = _numero.firstMatch(esta);
  if (o == null || e == null) return false;
  for (var i = 1; i <= 3; i++) {
    final d = int.parse(o[i]!) - int.parse(e[i]!);
    if (d != 0) return d > 0;
  }
  return o[4] == null && e[4] != null;
}
