import 'package:claude_manager_v3/api.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:shared_preferences/shared_preferences.dart';

void main() {
  const pc = Host('https://pc.tail1.ts.net', 'cpm_s=A');
  const nb = Host('https://notebook.tail1.ts.net', 'cpm_s=B');

  Future<Api> cargada() async {
    final a = Api();
    await a.cargar();
    return a;
  }

  test('el nombre sale de la primera parte de la dirección', () {
    expect(pc.nombre, 'pc');
    expect(nb.nombre, 'notebook');
  });

  test(
    'un vínculo guardado con el formato de antes pasa a ser la primera PC',
    () async {
      SharedPreferences.setMockInitialValues({
        'base': pc.base,
        'cookie': pc.cookie,
      });
      final a = await cargada();
      expect(a.hosts.map((h) => h.base), [pc.base]);
      expect(a.base, pc.base);
      expect(a.cookie, pc.cookie);
      expect(a.vinculada, isTrue);
    },
  );

  test('sin nada guardado no hay vínculo', () async {
    SharedPreferences.setMockInitialValues({});
    final a = await cargada();
    expect(a.vinculada, isFalse);
    expect(a.hosts, isEmpty);
  });

  test('cambiarA pasa a la otra PC y lo recuerda al reabrir', () async {
    SharedPreferences.setMockInitialValues({
      'hosts':
          '[{"base":"${pc.base}","cookie":"${pc.cookie}"},{"base":"${nb.base}","cookie":"${nb.cookie}"}]',
      'host_activo': pc.base,
    });
    final a = await cargada();
    expect(a.base, pc.base);
    await a.cambiarA(nb);
    expect(a.base, nb.base);
    expect(a.cookie, nb.cookie);
    final otra = await cargada();
    expect(otra.base, nb.base);
    expect(otra.cookie, nb.cookie);
    expect(otra.hosts, hasLength(2));
  });

  test('cambiarA ignora una PC que no está vinculada', () async {
    SharedPreferences.setMockInitialValues({
      'base': pc.base,
      'cookie': pc.cookie,
    });
    final a = await cargada();
    await a.cambiarA(nb);
    expect(a.base, pc.base);
  });

  test('desvincular con dos PC deja la otra activa; con una, sin vínculo', () async {
    SharedPreferences.setMockInitialValues({
      'hosts':
          '[{"base":"${pc.base}","cookie":"${pc.cookie}"},{"base":"${nb.base}","cookie":"${nb.cookie}"}]',
      'host_activo': pc.base,
    });
    final a = await cargada();
    await a.desvincular();
    expect(a.vinculada, isTrue);
    expect(a.base, nb.base);
    expect(a.hosts.map((h) => h.base), [nb.base]);
    await a.desvincular();
    expect(a.vinculada, isFalse);
    final otra = await cargada();
    expect(otra.vinculada, isFalse);
    expect(otra.hosts, isEmpty);
  });

  test('una lista guardada rota cae al vínculo de antes en vez de dejar la app sin conexión', () async {
    SharedPreferences.setMockInitialValues({
      'hosts': 'esto no es json',
      'base': pc.base,
      'cookie': pc.cookie,
    });
    final a = await cargada();
    expect(a.base, pc.base);
    expect(a.vinculada, isTrue);
  });

  test('conActiva incluye la activa aunque no esté en la lista', () {
    final a = Api()..usarLocal('http://127.0.0.1:8790', 'T');
    expect(a.conActiva.map((h) => h.base), ['http://127.0.0.1:8790']);
  });
}
