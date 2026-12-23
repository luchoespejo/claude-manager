import 'package:claude_manager_v3/modelos.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  test('la sesión trae los tipos de los subagentes en marcha', () {
    final s = Sesion.desde({
      'id': 's1',
      'agents': [
        {'id': 'a1', 'type': 'Explore', 'since': 1},
        {'id': 'a2', 'since': 2},
      ],
    });
    expect(s.agentes, ['Explore', 'agente']);
  });

  test('un servidor viejo, sin agents, no rompe nada', () {
    expect(Sesion.desde({'id': 's1'}).agentes, isEmpty);
  });
}
