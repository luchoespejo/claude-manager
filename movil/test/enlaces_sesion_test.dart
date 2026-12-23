import 'package:claude_manager_v3/api.dart';
import 'package:claude_manager_v3/chat.dart';
import 'package:claude_manager_v3/enlaces_sesion.dart';
import 'package:claude_manager_v3/modelos.dart';
import 'package:claude_manager_v3/screens/sesion_enlaces.dart';
import 'package:claude_manager_v3/textos.dart';
import 'package:claude_manager_v3/theme.dart';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:shared_preferences/shared_preferences.dart';

Mensaje _m(
  String rol,
  String texto, {
  String herramienta = '',
  String id = '',
}) => Mensaje(id: id, rol: rol, texto: texto, herramienta: herramienta);

const _cwd = '/home/yo/code/proy';
const _scratch =
    '/tmp/claude-1000/-home-yo-code-proy/abc/scratchpad/mensaje.md';

Sesion _ses() => Sesion(
  id: 's1',
  workspace: 'w',
  nombre: 'proy',
  perfil: 'p',
  cwd: _cwd,
  tipo: 'claude',
  viva: true,
  estado: 'idle',
  detalle: '',
  esOrquestador: false,
);

void main() {
  setUp(() => SharedPreferences.setMockInitialValues({}));

  group('extraerEnlaces', () {
    test('saca direcciones sin la puntuación de la oración', () {
      final r = extraerEnlaces([
        _m(
          'assistant',
          'Mirá https://claude.ai/artifact/abc123. Y también (https://x.io/a).',
        ),
      ], cwd: _cwd);
      expect(r.map((e) => e.valor), [
        'https://claude.ai/artifact/abc123',
        'https://x.io/a',
      ]);
      expect(r.every((e) => e.tipo == TipoEnlace.url), isTrue);
    });

    test(
      'un archivo dentro de la carpeta se puede abrir con su ruta relativa',
      () {
        final r = extraerEnlaces([
          _m(
            'assistant',
            'Quedó en `$_cwd/docs/ARQUITECTURA.md` y en lib/main.dart.',
          ),
        ], cwd: _cwd);
        final a = r.firstWhere((e) => e.valor.endsWith('ARQUITECTURA.md'));
        expect(a.abrible, isTrue);
        expect(a.rel, 'docs/ARQUITECTURA.md');
        final b = r.firstWhere((e) => e.valor == 'lib/main.dart');
        expect(b.rel, 'lib/main.dart');
      },
    );

    test('un archivo de afuera (scratchpad de /tmp) se lista pero no se puede abrir', () {
      final r = extraerEnlaces([
        _m('assistant', 'Dejé el mensaje en $_scratch listo para copiar.'),
      ], cwd: _cwd);
      expect(r.single.valor, _scratch);
      expect(r.single.abrible, isFalse);
      expect(r.single.titulo, 'mensaje.md');
    });

    test('la ruta de una dirección web no cuenta como archivo', () {
      final r = extraerEnlaces([
        _m('assistant', 'https://github.com/x/y/blob/main/README.md'),
      ], cwd: _cwd);
      expect(r.single.tipo, TipoEnlace.url);
    });

    test('rutas de la API y palabras con barra no son archivos', () {
      final r = extraerEnlaces([
        _m('assistant', 'Pedí /api/state y usá y/o la otra, o 3/4 del total.'),
      ], cwd: _cwd);
      expect(r, isEmpty);
    });

    test(
      'las herramientas que escriben aportan su archivo; una ruta cortada no',
      () {
        final r = extraerEnlaces([
          _m('tool', _scratch, herramienta: 'Write'),
          _m('tool', '$_cwd/lib/a.dart', herramienta: 'Edit'),
          _m('tool', '/tmp/muy/larga/cortada…', herramienta: 'Write'),
          _m('tool', 'ls -la /tmp/otra.md', herramienta: 'Bash'),
        ], cwd: _cwd);
        expect(r.map((e) => e.valor), ['$_cwd/lib/a.dart', _scratch]);
      },
    );

    test('lo más nuevo primero y sin repetir', () {
      final r = extraerEnlaces([
        _m('assistant', 'https://a.io/1'),
        _m('assistant', 'https://b.io/2 y de nuevo https://a.io/1'),
      ], cwd: _cwd);
      expect(r.map((e) => e.valor), ['https://b.io/2', 'https://a.io/1']);
    });

    test('una ruta con «..» no se ofrece para abrir', () {
      final r = extraerEnlaces([
        _m('assistant', 'Ver ../secretos/clave.txt'),
      ], cwd: _cwd);
      expect(r.every((e) => !e.abrible), isTrue);
    });
  });

  group('pestaña Enlaces', () {
    Future<Chat> montar(WidgetTester t, List<Mensaje> ms) async {
      t.view
        ..physicalSize = const Size(800, 2000)
        ..devicePixelRatio = 1;
      addTearDown(t.view.reset);
      final chat = Chat(Api(), 's1')..mensajes.addAll(ms);
      await t.pumpWidget(
        MaterialApp(
          theme: buildTheme(),
          home: Scaffold(
            body: PestanaEnlaces(api: Api(), chat: chat, sesion: _ses()),
          ),
        ),
      );
      return chat;
    }

    testWidgets('sin menciones muestra el estado vacío', (t) async {
      await montar(t, [_m('assistant', 'Hola')]);
      expect(find.text(T.enlacesVacio), findsOneWidget);
    });

    testWidgets('lista lo mencionado', (t) async {
      await montar(t, [
        _m('assistant', 'Mirá https://claude.ai/artifact/abc y $_scratch'),
      ]);
      expect(find.text('claude.ai/artifact/abc'), findsOneWidget);
      expect(find.text('mensaje.md'), findsOneWidget);
    });

    testWidgets(
      'un archivo de afuera ofrece pedirle a Claude una copia en .docs.tmp/',
      (t) async {
        final chat = await montar(t, [_m('assistant', 'Está en $_scratch')]);
        await t.tap(find.text('mensaje.md'));
        await t.pumpAndSettle();
        expect(find.text(T.enlaceFueraDeCarpeta), findsOneWidget);
        expect(find.text(T.copiarRuta), findsOneWidget);
        await t.tap(find.text(T.guardarEnDocs));
        await t.pumpAndSettle();
        // Sin conexión el mensaje queda en la cola local, que es lo que se manda al reconectar.
        expect(chat.pendientes.single, pedirCopiaEnCarpetaTemporal(_scratch));
        expect(chat.pendientes.single, contains('.docs.tmp/mensaje.md'));
        expect(find.text(T.copiaPedida), findsOneWidget);
      },
    );

    testWidgets('mantener apretado una dirección ofrece copiarla', (t) async {
      await montar(t, [_m('assistant', 'https://x.io/a')]);
      await t.longPress(find.text('x.io/a'));
      await t.pumpAndSettle();
      expect(find.text(T.copiar), findsOneWidget);
    });
  });
}
