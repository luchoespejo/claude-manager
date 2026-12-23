import 'package:claude_manager_v3/api.dart';
import 'package:claude_manager_v3/modelos.dart';
import 'package:claude_manager_v3/screens/sesion_archivos.dart';
import 'package:claude_manager_v3/screens/sesion_git.dart';
import 'package:claude_manager_v3/screens/sesion_historial.dart';
import 'package:claude_manager_v3/textos.dart';
import 'package:claude_manager_v3/theme.dart';
import 'package:claude_manager_v3/tiempo.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';

/// Api que contesta desde un mapa ruta → respuesta (JSON ya decodificado o texto) o error, y anota qué se pidió.
class _ApiMapa extends Api {
  _ApiMapa(this.respuestas);

  final Map<String, Object> respuestas;
  final pedidos = <String>[];

  Object _buscar(String ruta) {
    pedidos.add(ruta);
    final r = respuestas[ruta];
    if (r == null) throw ApiError(404, 'no hay $ruta');
    if (r is ApiError) throw r;
    return r;
  }

  @override
  Future<dynamic> obtener(String ruta) async => _buscar(ruta);

  @override
  Future<String> obtenerTexto(String ruta) async => _buscar(ruta) as String;

  @override
  Future<Uint8List> obtenerBytes(String ruta) async =>
      _buscar(ruta) as Uint8List;
}

Future<void> _montar(WidgetTester t, Widget w) => t.pumpWidget(
  MaterialApp(
    theme: buildTheme(),
    home: Scaffold(body: w),
  ),
);

Sesion _ses({String conv = ''}) => Sesion(
  id: 's1',
  workspace: 'w',
  nombre: 'n',
  perfil: 'work',
  cwd: '/x/proyecto',
  tipo: 'claude',
  viva: true,
  estado: 'idle',
  detalle: '',
  esOrquestador: false,
  conversacion: conv,
);

void main() {
  group('modelos', () {
    test('CambioGit: modo de diff y letra', () {
      CambioGit c(String x, String y, [String tipo = 'change']) =>
          CambioGit(ruta: 'a', x: x, y: y, tipo: tipo);
      expect(c('.', 'M').modoDiff, 'worktree');
      expect(c('M', '.').modoDiff, 'staged');
      expect(c('M', 'M').modoDiff, 'worktree');
      expect(c('?', '?', 'untracked').modoDiff, 'untracked');
      expect(c('?', '?', 'untracked').letra, '??');
      expect(c('.', 'M').letra, 'M');
      expect(c('A', '.').letra, 'A');
      expect(c('.', 'D').letra, 'D');
      expect(c('U', 'U', 'conflict').letra, 'U');
    });

    test('EstadoGit: sin repo, y con repo', () {
      expect(EstadoGit.desde({'repo': false}, null).hayRepo, isFalse);
      final g = EstadoGit.desde(
        {
          'repo': true,
          'branch': 'main',
          'ahead': 2,
          'behind': 1,
          'files': [
            {'path': 'a.txt', 'x': '.', 'y': 'M', 'kind': 'change'},
          ],
        },
        {
          'commits': [
            {'hash': 'abcdef1234', 'subject': 'algo', 'at': 100},
          ],
        },
      );
      expect((g.rama, g.porSubir, g.porBajar), ('main', 2, 1));
      expect(g.cambios.single.ruta, 'a.txt');
      expect(g.commits.single.corto, 'abcdef1');
    });

    test('hace(): tramos', () {
      final ahora = DateTime(2026, 10, 21, 12);
      int antes(Duration d) => ahora.subtract(d).millisecondsSinceEpoch ~/ 1000;
      expect(
        hace(antes(const Duration(seconds: 5)), ahora: ahora),
        'hace un momento',
      );
      expect(
        hace(antes(const Duration(minutes: 7)), ahora: ahora),
        'hace 7 min',
      );
      expect(hace(antes(const Duration(hours: 3)), ahora: ahora), 'hace 3 h');
      expect(hace(antes(const Duration(days: 1)), ahora: ahora), 'ayer');
      expect(hace(antes(const Duration(days: 4)), ahora: ahora), 'hace 4 días');
      expect(
        hace(antes(const Duration(days: 90)), ahora: ahora),
        'hace 3 meses',
      );
    });

    test('colorDeLineaDiff', () {
      expect(colorDeLineaDiff('+nuevo').texto, C.ok);
      expect(colorDeLineaDiff('-viejo').texto, C.bad);
      expect(colorDeLineaDiff('@@ -1 +1 @@').texto, C.accent);
      expect(colorDeLineaDiff('+++ b/a').texto, C.mute);
      expect(colorDeLineaDiff(' igual').texto, isNull);
    });
  });

  group('Archivos', () {
    final raiz = {
      'path': '.',
      'entries': [
        {'name': 'docs', 'dir': true},
        {'name': 'README.md', 'dir': false},
        {'name': 'a.bin', 'dir': false},
      ],
    };

    testWidgets(
      'lista carpetas y archivos con el recorrido y el aviso de solo lectura',
      (t) async {
        final api = _ApiMapa({'/api/sessions/s1/files?path=': raiz});
        await _montar(t, Archivos(api: api, sesionId: 's1', raiz: 'proyecto'));
        await t.pumpAndSettle();
        expect(find.text('proyecto'), findsOneWidget);
        expect(find.text('docs'), findsOneWidget);
        expect(find.text('README.md'), findsOneWidget);
        expect(find.text(T.avisoSoloLectura), findsOneWidget);
        expect(find.text(T.subirNivel), findsNothing);
      },
    );

    testWidgets('entrar a una carpeta y volver con «Subir un nivel»', (
      t,
    ) async {
      final api = _ApiMapa({
        '/api/sessions/s1/files?path=': raiz,
        '/api/sessions/s1/files?path=docs': {
          'path': 'docs',
          'entries': [
            {'name': 'ARQ.md', 'dir': false},
          ],
        },
      });
      await _montar(t, Archivos(api: api, sesionId: 's1', raiz: 'proyecto'));
      await t.pumpAndSettle();
      await t.tap(find.text('docs'));
      await t.pumpAndSettle();
      expect(find.text('proyecto / docs'), findsOneWidget);
      expect(find.text('ARQ.md'), findsOneWidget);
      await t.tap(find.text(T.subirNivel));
      await t.pumpAndSettle();
      expect(find.text('README.md'), findsOneWidget);
    });

    testWidgets('carpeta vacía', (t) async {
      final api = _ApiMapa({
        '/api/sessions/s1/files?path=': {'entries': []},
      });
      await _montar(t, Archivos(api: api, sesionId: 's1', raiz: 'p'));
      await t.pumpAndSettle();
      expect(find.text(T.carpetaVacia), findsOneWidget);
    });

    testWidgets('error del servidor: muestra el mensaje y reintenta', (
      t,
    ) async {
      final api = _ApiMapa({
        '/api/sessions/s1/files?path=': ApiError(400, 'la ruta no existe'),
      });
      await _montar(t, Archivos(api: api, sesionId: 's1', raiz: 'p'));
      await t.pumpAndSettle();
      expect(find.text('la ruta no existe'), findsOneWidget);
      api.respuestas['/api/sessions/s1/files?path='] = raiz;
      await t.tap(find.text(T.reintentar));
      await t.pumpAndSettle();
      expect(find.text('docs'), findsOneWidget);
    });
    testWidgets('mantener apretado un archivo copia su ruta completa o la del repo', (t) async {
      final copiado = <String>[];
      TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
          .setMockMethodCallHandler(SystemChannels.platform, (c) async {
        if (c.method == 'Clipboard.setData') copiado.add((c.arguments as Map)['text'] as String);
        return null;
      });
      addTearDown(
        () => TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
            .setMockMethodCallHandler(SystemChannels.platform, null),
      );
      final api = _ApiMapa({
        '/api/sessions/s1/files?path=': raiz,
        '/api/sessions/s1/files?path=docs': {
          'entries': [
            {'name': 'ARQ.md', 'dir': false},
          ],
        },
      });
      await _montar(t, Archivos(api: api, sesionId: 's1', raiz: 'p', cwd: '/home/dev/tienda'));
      await t.pumpAndSettle();
      await t.tap(find.text('docs'));
      await t.pumpAndSettle();

      await t.longPress(find.text('ARQ.md'));
      await t.pumpAndSettle();
      expect(find.text('/home/dev/tienda/docs/ARQ.md'), findsOneWidget);
      await t.tap(find.text(T.copiarRutaCompleta));
      await t.pumpAndSettle();
      expect(copiado.single, '/home/dev/tienda/docs/ARQ.md');
      expect(find.text(T.rutaCopiada), findsOneWidget);

      await t.longPress(find.text('ARQ.md'));
      await t.pumpAndSettle();
      await t.tap(find.text(T.copiarRutaEnRepo));
      await t.pumpAndSettle();
      expect(copiado.last, 'docs/ARQ.md');
    });

    testWidgets('sin la carpeta de la sesión solo ofrece la ruta dentro del repo', (t) async {
      final api = _ApiMapa({'/api/sessions/s1/files?path=': raiz});
      await _montar(t, Archivos(api: api, sesionId: 's1', raiz: 'p'));
      await t.pumpAndSettle();
      await t.longPress(find.text('README.md'));
      await t.pumpAndSettle();
      expect(find.text(T.copiarRutaCompleta), findsNothing);
      expect(find.text(T.copiarRutaEnRepo), findsOneWidget);
    });

    test('unirRuta respeta la barra de la ruta de la sesión', () {
      expect(unirRuta('/home/dev/p', 'docs/a.md'), '/home/dev/p/docs/a.md');
      expect(unirRuta('/home/dev/p/', 'a.md'), '/home/dev/p/a.md');
      expect(unirRuta(r'C:\Users\dev\p', 'docs/a.md'), r'C:\Users\dev\p\docs\a.md');
      expect(unirRuta('', 'docs/a.md'), 'docs/a.md');
    });
  });

  group('Visor', () {
    Future<void> abrir(WidgetTester t, Api api, String ruta) async {
      await _montar(t, Visor(api: api, sesionId: 's1', ruta: ruta));
      await t.pumpAndSettle();
    }

    testWidgets('copiar: deja el contenido entero en el portapapeles', (t) async {
      String? copiado;
      t.binding.defaultBinaryMessenger.setMockMethodCallHandler(
        SystemChannels.platform,
        (call) async {
          if (call.method == 'Clipboard.setData') {
            copiado = (call.arguments as Map)['text'] as String?;
          }
          return null;
        },
      );
      addTearDown(
        () => t.binding.defaultBinaryMessenger
            .setMockMethodCallHandler(SystemChannels.platform, null),
      );
      final api = _ApiMapa({
        '/api/sessions/s1/file?path=notas.md': '# Título\n\nPárrafo uno.\n\nPárrafo dos.',
      });
      await abrir(t, api, 'notas.md');
      await t.tap(find.byTooltip(T.copiarArchivo));
      await t.pump();
      expect(copiado, '# Título\n\nPárrafo uno.\n\nPárrafo dos.');
      expect(find.text(T.archivoCopiado), findsOneWidget);
    });

    testWidgets('texto: lo muestra y pide la ruta codificada', (t) async {
      final api = _ApiMapa({
        '/api/sessions/s1/file?path=src%2Fa.dart': 'void main() {}',
      });
      await abrir(t, api, 'src/a.dart');
      expect(find.text('void main() {}'), findsOneWidget);
      expect(find.text('a.dart'), findsOneWidget);
      expect(
        find.text(T.vistaFormateada),
        findsNothing,
      ); // solo los .md tienen vista
    });

    testWidgets('markdown: formateado y se puede pasar a código', (t) async {
      final api = _ApiMapa({
        '/api/sessions/s1/file?path=R.md': '# Titulo\n\nhola **mundo**',
      });
      await abrir(t, api, 'R.md');
      expect(find.text('Titulo'), findsOneWidget);
      expect(find.text('# Titulo\n\nhola **mundo**'), findsNothing);
      await t.tap(find.text(T.vistaCodigo));
      await t.pumpAndSettle();
      expect(find.text('# Titulo\n\nhola **mundo**'), findsOneWidget);
    });

    testWidgets('binario (415): dice que no se puede mostrar', (t) async {
      await abrir(
        t,
        _ApiMapa({
          '/api/sessions/s1/file?path=a.bin': ApiError(415, 'archivo binario'),
        }),
        'a.bin',
      );
      expect(find.text(T.noSePuedeMostrar), findsOneWidget);
    });

    testWidgets('una imagen se pide por su ruta y se dibuja', (t) async {
      final api = _ApiMapa({
        // PNG mínimo de 1x1.
        '/api/sessions/s1/image?path=captura.png': Uint8List.fromList(const [
          0x89,
          0x50,
          0x4e,
          0x47,
          0x0d,
          0x0a,
          0x1a,
          0x0a,
          0,
          0,
          0,
          0x0d,
          0x49,
          0x48,
          0x44,
          0x52,
          0,
          0,
          0,
          1,
          0,
          0,
          0,
          1,
          8,
          6,
          0,
          0,
          0,
          0x1f,
          0x15,
          0xc4,
          0x89,
          0,
          0,
          0,
          0x0d,
          0x49,
          0x44,
          0x41,
          0x54,
          0x78,
          0x9c,
          0x63,
          0xf8,
          0xff,
          0xff,
          0x3f,
          0,
          5,
          0xfe,
          2,
          0xfe,
          0xa7,
          0x35,
          0x81,
          0x84,
          0,
          0,
          0,
          0,
          0x49,
          0x45,
          0x4e,
          0x44,
          0xae,
          0x42,
          0x60,
          0x82,
        ]),
      });
      await abrir(t, api, 'captura.png');
      expect(api.pedidos, ['/api/sessions/s1/image?path=captura.png']);
      expect(find.byType(InteractiveViewer), findsOneWidget);
    });

    testWidgets('imagen sensible (403): dice que solo se ve desde la PC', (
      t,
    ) async {
      await abrir(
        t,
        _ApiMapa({'/api/sessions/s1/image?path=.env.png': ApiError(403, 'x')}),
        '.env.png',
      );
      expect(find.text(T.archivoSensible), findsOneWidget);
    });

    testWidgets('sensible (403): dice que solo se ve desde la PC', (t) async {
      await abrir(
        t,
        _ApiMapa({'/api/sessions/s1/file?path=.env': ApiError(403, 'x')}),
        '.env',
      );
      expect(find.text(T.archivoSensible), findsOneWidget);
    });
  });

  group('Git', () {
    final estado = {
      'repo': true,
      'branch': 'feat/ui',
      'ahead': 2,
      'behind': 0,
      'files': [
        {'path': 'README.md', 'x': '.', 'y': 'M', 'kind': 'change'},
        {'path': 'docs/plan.md', 'x': '?', 'y': '?', 'kind': 'untracked'},
      ],
    };
    final grafo = {
      'commits': [
        {
          'hash': '3fbea87aaaa',
          'subject': 'resaltar pestaña',
          'at': DateTime.now().millisecondsSinceEpoch ~/ 1000 - 3 * 86400,
        },
      ],
    };

    test('infoCambio da ícono y nombre a cada letra de estado', () {
      expect(infoCambio('??').$2, T.cambioNuevo);
      expect(infoCambio('D').$2, T.cambioBorrado);
      expect(infoCambio('U').$2, T.cambioConflicto);
      expect(infoCambio('M').$2, T.cambioModificado);
    });

    testWidgets('rama, adelanto, cambios y commits', (t) async {
      final api = _ApiMapa({
        '/api/sessions/s1/git': estado,
        '/api/sessions/s1/git/graph?limit=15': grafo,
      });
      await _montar(t, PestanaGit(api: api, sesionId: 's1'));
      await t.pumpAndSettle();
      expect(find.text('feat/ui'), findsOneWidget);
      expect(find.text(T.porSubirBajar(2, 0)), findsOneWidget);
      expect(find.text('README.md'), findsOneWidget);
      expect(find.text('??'), findsOneWidget);
      expect(find.text('3fbea87'), findsOneWidget);
      expect(find.text('hace 3 días'), findsOneWidget);
      expect(find.text(T.avisoGit), findsOneWidget);
    });

    testWidgets('muestra la carpeta del repositorio', (t) async {
      final api = _ApiMapa({
        '/api/sessions/s1/git': {...estado, 'name': 'claude-manager-fixes'},
        '/api/sessions/s1/git/graph?limit=15': grafo,
      });
      await _montar(t, PestanaGit(api: api, sesionId: 's1'));
      await t.pumpAndSettle();
      expect(find.text('claude-manager-fixes'), findsOneWidget);
    });

    testWidgets('un aviso vuelve a pedir y cambia la rama sin parpadeo', (
      t,
    ) async {
      final respuestas = <String, Object>{
        '/api/sessions/s1/git': estado,
        '/api/sessions/s1/git/graph?limit=15': grafo,
      };
      final api = _ApiMapa(respuestas);
      final avisos = ChangeNotifier();
      await _montar(t, PestanaGit(api: api, sesionId: 's1', avisos: avisos));
      await t.pumpAndSettle();
      expect(find.text('feat/ui'), findsOneWidget);

      respuestas['/api/sessions/s1/git'] = {...estado, 'branch': 'fix/otra'};
      // ignore: invalid_use_of_protected_member, invalid_use_of_visible_for_testing_member
      avisos.notifyListeners();
      await t.pump();
      expect(find.byType(CircularProgressIndicator), findsNothing);
      await t.pumpAndSettle();
      expect(find.text('fix/otra'), findsOneWidget);
      expect(find.text('feat/ui'), findsNothing);
    });

    testWidgets('si el pedido de un aviso falla, queda lo que se veía', (
      t,
    ) async {
      final respuestas = <String, Object>{
        '/api/sessions/s1/git': estado,
        '/api/sessions/s1/git/graph?limit=15': grafo,
      };
      final avisos = ChangeNotifier();
      await _montar(
        t,
        PestanaGit(api: _ApiMapa(respuestas), sesionId: 's1', avisos: avisos),
      );
      await t.pumpAndSettle();

      respuestas['/api/sessions/s1/git'] = ApiError(500, 'caído');
      // ignore: invalid_use_of_protected_member, invalid_use_of_visible_for_testing_member
      avisos.notifyListeners();
      await t.pumpAndSettle();
      expect(find.text('feat/ui'), findsOneWidget);
      expect(find.text(T.reintentar), findsNothing);
    });

    testWidgets('arrastrar hacia abajo vuelve a pedir', (t) async {
      final respuestas = <String, Object>{
        '/api/sessions/s1/git': estado,
        '/api/sessions/s1/git/graph?limit=15': grafo,
      };
      final api = _ApiMapa(respuestas);
      await _montar(t, PestanaGit(api: api, sesionId: 's1'));
      await t.pumpAndSettle();
      final antes = api.pedidos.length;
      await t.fling(find.byType(ListView), const Offset(0, 300), 1000);
      await t.pumpAndSettle();
      expect(api.pedidos.length, greaterThan(antes));
    });

    testWidgets('sin repo avisa y no pide el grafo', (t) async {
      final api = _ApiMapa({
        '/api/sessions/s1/git': {'repo': false},
      });
      await _montar(t, PestanaGit(api: api, sesionId: 's1'));
      await t.pumpAndSettle();
      expect(find.text(T.sinRepo), findsOneWidget);
      expect(api.pedidos, ['/api/sessions/s1/git']);
    });

    testWidgets(
      'tocar un cambio abre su diff con el modo correcto y lo colorea',
      (t) async {
        final api = _ApiMapa({
          '/api/sessions/s1/git': estado,
          '/api/sessions/s1/git/graph?limit=15': grafo,
          '/api/sessions/s1/git/diff?path=README.md&mode=worktree':
              '@@ -1 +1 @@\n-viejo\n+nuevo',
          '/api/sessions/s1/git/diff?path=docs%2Fplan.md&mode=untracked':
              '+todo nuevo',
        });
        await _montar(t, PestanaGit(api: api, sesionId: 's1'));
        await t.pumpAndSettle();
        await t.tap(find.text('README.md'));
        await t.pumpAndSettle();
        expect(find.text('-viejo'), findsOneWidget);
        expect(find.text('+nuevo'), findsOneWidget);
        await t.tap(find.byTooltip(T.volver));
        await t.pumpAndSettle();
        await t.tap(find.text('docs/plan.md'));
        await t.pumpAndSettle();
        expect(find.text('+todo nuevo'), findsOneWidget);
      },
    );

    testWidgets('tocar un commit pide el diff del commit', (t) async {
      final api = _ApiMapa({
        '/api/sessions/s1/git': estado,
        '/api/sessions/s1/git/graph?limit=15': grafo,
        '/api/sessions/s1/git/diff?mode=commit&hash=3fbea87aaaa':
            'commit 3fbea87',
      });
      await _montar(t, PestanaGit(api: api, sesionId: 's1'));
      await t.pumpAndSettle();
      await t.tap(find.text('resaltar pestaña'));
      await t.pumpAndSettle();
      expect(find.text('commit 3fbea87'), findsOneWidget);
    });

    testWidgets('diff de un archivo sensible: 403 con el motivo', (t) async {
      final api = _ApiMapa({
        '/api/sessions/s1/git': estado,
        '/api/sessions/s1/git/graph?limit=15': grafo,
        '/api/sessions/s1/git/diff?path=README.md&mode=worktree': ApiError(
          403,
          'x',
        ),
      });
      await _montar(t, PestanaGit(api: api, sesionId: 's1'));
      await t.pumpAndSettle();
      await t.tap(find.text('README.md'));
      await t.pumpAndSettle();
      expect(find.text(T.archivoSensible), findsOneWidget);
    });
  });

  group('Historial', () {
    testWidgets('lista conversaciones y marca la actual', (t) async {
      final api = _ApiMapa({
        '/api/sessions/s1/chats': [
          {
            'id': 'c1',
            'title': 'Rediseño de nueva sesión',
            'at': DateTime.now().millisecondsSinceEpoch ~/ 1000 - 86400,
          },
          {
            'id': 'c2',
            'title': 'Esta conversación',
            'at': DateTime.now().millisecondsSinceEpoch ~/ 1000,
          },
        ],
      });
      await _montar(
        t,
        Historial(
          api: api,
          sesion: _ses(conv: 'c2'),
        ),
      );
      await t.pumpAndSettle();
      expect(find.text('Rediseño de nueva sesión'), findsOneWidget);
      expect(find.text(T.actual), findsOneWidget);
      expect(find.text(T.avisoHistorial), findsOneWidget);
    });

    testWidgets('sin conversaciones', (t) async {
      await _montar(
        t,
        Historial(
          api: _ApiMapa({'/api/sessions/s1/chats': []}),
          sesion: _ses(),
        ),
      );
      await t.pumpAndSettle();
      expect(find.text(T.sinConversaciones), findsOneWidget);
    });
  });
}
