import 'package:flutter_test/flutter_test.dart';
import 'package:claude_manager_v3/modelos.dart';

Sesion _ses(Map<String, dynamic> extra) => Sesion.desde({
  'id': '60f84cc9',
  'name': 'bugs',
  'workspace': 'w1',
  ...extra,
});

void main() {
  test('con otra sesión igual en el workspace, el rótulo lleva el id corto', () {
    final s = _ses({'tag': '60f8'});
    expect(s.etiqueta, '60f8');
    expect(s.rotulo, 'bugs · 60f8');
  });

  test('sin repetición el rótulo es solo el nombre', () {
    expect(_ses({}).rotulo, 'bugs');
  });
}
