import 'package:claude_manager_v3/modelos.dart';
import 'package:claude_manager_v3/preferencias.dart';
import 'package:claude_manager_v3/vigia.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:shared_preferences/shared_preferences.dart';

Estado _estado(
  Map<String, String> estados, {
  Set<String> shells = const {},
  Set<String> orqs = const {},
}) => Estado.desde({
  'boot': 'b',
  'workspaces': [],
  'sessions': [
    for (final e in estados.entries)
      {
        'id': e.key,
        'name': 'ses-${e.key}',
        'kind': shells.contains(e.key) ? 'shell' : 'claude',
        'alive': true,
        'state': e.value,
        'detail': 'detalle ${e.key}',
        if (orqs.contains(e.key)) 'orchestrator': {},
      },
  ],
});

Permiso _perm(
  String id,
  String ses, {
  String tool = 'Bash',
  Map<String, dynamic>? entrada,
}) => Permiso.desde({
  'id': id,
  'sid': ses,
  'tool': tool,
  'input': entrada ?? {'command': 'ls'},
  'created': 1,
});

final _noche = DateTime(2026, 10, 21, 2);
final _dia = DateTime(2026, 10, 21, 14);

void main() {
  late Vigia v;
  late Preferencias pref;
  setUp(() {
    v = Vigia();
    pref = Preferencias();
    SharedPreferences.setMockInitialValues({});
  });

  test('la primera foto fija el punto de partida y no avisa nada, ni de un permiso ya pendiente', () {
    expect(
      v.comparar(_estado({'a': 'attention'}), [_perm('p1', 'a')], pref),
      isEmpty,
    );
    expect(v.hayBase, isTrue);
  });

  test('un permiso nuevo avisa con los datos para decidir; el mismo permiso no avisa dos veces', () {
    v.comparar(_estado({'a': 'working'}), [], pref);
    final a = v.comparar(_estado({'a': 'attention'}), [_perm('p1', 'a')], pref);
    expect(a.single.tipo, TipoAviso.permiso);
    expect(a.single.permiso, 'p1');
    expect(a.single.titulo, 'ses-a pide permiso');
    expect(a.single.cuerpo, 'Bash: ls');
    expect(
      v.comparar(_estado({'a': 'attention'}), [_perm('p1', 'a')], pref),
      isEmpty,
    );
  });

  test('un permiso no se repite como «te necesita» aunque la sesión pase a atención', () {
    v.comparar(_estado({'a': 'working'}), [], pref);
    final a = v.comparar(_estado({'a': 'attention'}), [_perm('p1', 'a')], pref);
    expect(a.where((x) => x.tipo == TipoAviso.espera), isEmpty);
  });

  test('una pregunta avisa como pregunta, sin botones de permiso', () {
    v.comparar(_estado({'a': 'working'}), [], pref);
    final a = v.comparar(_estado({'a': 'attention'}), [
      _perm(
        'q1',
        'a',
        tool: 'AskUserQuestion',
        entrada: {
          'questions': [
            {'question': '¿Cuál?', 'options': []},
          ],
        },
      ),
    ], pref);
    expect(a.single.tipo, TipoAviso.pregunta);
    expect(a.single.permiso, isNull);
    expect(a.single.cuerpo, '¿Cuál?');
  });

  test(
    'cuando el permiso se resuelve (en la PC o en la app) el aviso se retira',
    () {
      v.comparar(_estado({'a': 'working'}), [], pref);
      v.comparar(_estado({'a': 'attention'}), [_perm('p1', 'a')], pref);
      final a = v.comparar(_estado({'a': 'working'}), [], pref);
      expect(a.map((x) => x.tipo), contains(TipoAviso.retirar));
      expect(a.firstWhere((x) => x.tipo == TipoAviso.retirar).sesion, 'a');
    },
  );

  test('trabajando → quieta: «terminó»; trabajando → atención sin permiso: «te necesita»', () {
    v.comparar(_estado({'a': 'working', 'b': 'working'}), [], pref);
    final a = v.comparar(_estado({'a': 'idle', 'b': 'attention'}), [], pref);
    expect(a.firstWhere((x) => x.sesion == 'a').tipo, TipoAviso.termino);
    expect(a.firstWhere((x) => x.sesion == 'b').tipo, TipoAviso.espera);
    expect(v.sinVer, {'a'});
  });

  test('una sesión que vuelve a trabajar deja de estar «sin ver» y retira su aviso', () {
    v.comparar(_estado({'a': 'working'}), [], pref);
    v.comparar(_estado({'a': 'idle'}), [], pref);
    final a = v.comparar(_estado({'a': 'working'}), [], pref);
    expect(v.sinVer, isEmpty);
    expect(a.single.tipo, TipoAviso.retirar);
  });

  test('las terminales y los orquestadores no avisan', () {
    v.comparar(
      _estado({'s': 'working', 'o': 'working'}, shells: {'s'}, orqs: {'o'}),
      [],
      pref,
    );
    expect(
      v.comparar(
        _estado({'s': 'idle', 'o': 'idle'}, shells: {'s'}, orqs: {'o'}),
        [],
        pref,
      ),
      isEmpty,
    );
  });

  test('sin avisar lo que se apagó en las preferencias', () {
    pref.sesionTermino = false;
    pref.permisos = false;
    v.comparar(_estado({'a': 'working'}), [], pref);
    expect(v.comparar(_estado({'a': 'idle'}), [], pref), isEmpty);
    v.comparar(_estado({'a': 'working'}), [], pref);
    expect(
      v
          .comparar(_estado({'a': 'attention'}), [_perm('p1', 'a')], pref)
          .where((x) => x.tipo == TipoAviso.permiso),
      isEmpty,
    );
  });

  test('de noche con «no molestar» se silencia lo no urgente pero los permisos igual avisan', () {
    pref.noMolestar = true;
    v.comparar(_estado({'a': 'working', 'b': 'working'}), [], pref);
    final a = v.comparar(
      _estado({'a': 'idle', 'b': 'attention'}),
      [_perm('p1', 'b')],
      pref,
      ahora: _noche,
    );
    expect(a.map((x) => x.tipo).toSet(), {TipoAviso.permiso});
    // De día no se silencia nada.
    final v2 = Vigia()..comparar(_estado({'a': 'working'}), [], pref);
    expect(
      v2.comparar(_estado({'a': 'idle'}), [], pref, ahora: _dia).single.tipo,
      TipoAviso.termino,
    );
  });

  test('una sesión cerrada se retira y deja de contar como «sin ver»', () {
    v.comparar(_estado({'a': 'working'}), [], pref);
    v.comparar(_estado({'a': 'idle'}), [], pref);
    final a = v.comparar(_estado({}), [], pref);
    expect(a.single.tipo, TipoAviso.retirar);
    expect(v.sinVer, isEmpty);
  });

  test('resumen del aviso fijo: cuenta lo que necesita, trabaja y terminó', () {
    v.comparar(
      _estado({'a': 'working', 'b': 'working', 'c': 'idle'}),
      [],
      pref,
    );
    final e = _estado({'a': 'idle', 'b': 'attention', 'c': 'working'});
    v.comparar(e, [], pref);
    final r = v.resumen(e, []);
    expect(
      r.split('\n').first,
      '3 sesiones · 1 te necesita · 1 trabajando · 1 terminó sin ver',
    );
    expect(r, contains('• ses-b · te necesita'));
    expect(r, contains('• ses-a · terminó'));
    expect(r, contains('• ses-c · trabajando'));
    expect(
      Vigia().resumen(_estado({'a': 'idle'}), []),
      contains('sin novedades'),
    );
  });

  group('Preferencias', () {
    test('se guardan y se vuelven a leer; recargar ve lo que escribió otro aislado', () async {
      SharedPreferences.setMockInitialValues({});
      final p = Preferencias(
        noMolestar: true,
        huellaPermisos: true,
        sesionTermino: false,
      );
      await p.guardar();
      final r = await Preferencias.cargar(recargar: true);
      expect(r.noMolestar, isTrue);
      expect(r.huellaPermisos, isTrue);
      expect(r.sesionTermino, isFalse);
      expect(r.permisos, isTrue);
    });
    test('la franja de silencio cruza la medianoche', () {
      final p = Preferencias(noMolestar: true);
      expect(p.enSilencio(DateTime(2026, 1, 1, 23)), isTrue);
      expect(p.enSilencio(DateTime(2026, 1, 1, 6, 59)), isTrue);
      expect(p.enSilencio(DateTime(2026, 1, 1, 7)), isFalse);
      expect(p.enSilencio(DateTime(2026, 1, 1, 22, 59)), isFalse);
      expect(Preferencias().enSilencio(DateTime(2026, 1, 1, 2)), isFalse);
    });
  });
}
