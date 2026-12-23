import 'dart:convert';
import 'dart:io';

import 'package:claude_manager_v3/api.dart';
import 'package:claude_manager_v3/chat.dart';
import 'package:claude_manager_v3/controlador.dart';
import 'package:claude_manager_v3/dictado.dart';
import 'package:claude_manager_v3/imagen.dart';
import 'package:claude_manager_v3/modelos.dart';
import 'package:claude_manager_v3/screens/sesion.dart';
import 'package:claude_manager_v3/textos.dart';
import 'package:claude_manager_v3/theme.dart';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';

class _Grabadora implements Grabadora {
  bool dePermiso = true;
  bool falla = false;
  List<int>? audio = [1, 2, 3, 4];
  final eventos = <String>[];

  @override
  Future<bool> permiso() async => dePermiso;

  @override
  Future<void> iniciar() async {
    if (falla) throw StateError('x');
    eventos.add('iniciar');
  }

  @override
  Future<List<int>?> detener() async {
    eventos.add('detener');
    return audio;
  }

  @override
  Future<void> cancelar() async => eventos.add('cancelar');

  @override
  Future<void> liberar() async => eventos.add('liberar');
}

/// Servidor falso para el audio y la imagen: guarda lo recibido y contesta como el servidor.
class _Falso {
  late HttpServer srv;
  final pedidos = <String>[];
  List<int> ultimoCuerpo = [];
  String? ultimoTipo;
  int statusTranscribe = 200;

  /// Un servidor viejo, sin la ruta de archivos.
  bool sinAttach = false;
  String texto = 'hola desde el micrófono';

  Future<String> iniciar() async {
    srv = await HttpServer.bind('127.0.0.1', 0);
    srv.listen((req) async {
      pedidos.add('${req.method} ${req.uri.path}');
      ultimoTipo = req.headers.contentType?.mimeType;
      final b = <int>[];
      await for (final c in req) {
        b.addAll(c);
      }
      ultimoCuerpo = b;
      final r = req.response;
      if (req.uri.path == '/api/transcribe') {
        r.statusCode = statusTranscribe;
        r.write(
          statusTranscribe == 200
              ? jsonEncode({'text': texto})
              : 'Whisper local no está instalado en esta PC',
        );
      } else if (req.uri.path == '/api/transcribe/warm') {
        r.statusCode = 204;
      } else if (req.uri.path.endsWith('/attach') && !sinAttach) {
        r.write(jsonEncode({'path': '/runtime/pegado/ab12cd34-informe.pdf'}));
      } else if (req.uri.path.endsWith('/image')) {
        r.write(jsonEncode({'path': '/runtime/pegado/img-ab12.png'}));
      } else {
        r.statusCode = 404;
      }
      await r.close();
    });
    return 'http://127.0.0.1:${srv.port}';
  }
}

class _Selector implements Selector {
  ArchivoImagen? img = ArchivoImagen(
    nombre: 'captura-panel.png',
    bytes: List.filled(93 * 1024, 7),
  );

  @override
  Future<ArchivoImagen?> camara() async => img;

  @override
  Future<ArchivoImagen?> galeria() async => img;

  ArchivoImagen? doc;

  @override
  Future<ArchivoImagen?> archivo() async => doc;

  /// Cada pulsación de la galería devuelve estas (por defecto, la imagen suelta).
  List<ArchivoImagen>? varias;
  int? limitePedido;

  @override
  Future<List<ArchivoImagen>> galeriaVarias(int limite) async {
    limitePedido = limite;
    return varias ?? [?img];
  }
}

class _Chat extends Chat {
  _Chat(super.api, super.id) {
    cargado = true;
    conectado = true;
  }

  final enviados = <String>[];
  bool conexion = true;

  @override
  Future<void> iniciar() async {}

  @override
  bool enviar(String texto, {bool ya = false}) {
    if (!conexion) return false;
    enviados.add(texto);
    return true;
  }
}

void main() {
  late _Falso falso;
  late Api api;

  setUp(() async {
    // El binding de testWidgets bloquea el HTTP real (todo da 400): estas pruebas hablan con un servidor local de verdad.
    HttpOverrides.global = null;
    falso = _Falso();
    api = Api()..usarLocal(await falso.iniciar(), 'T');
  });
  tearDown(() => falso.srv.close(force: true));

  group('ArchivoImagen', () {
    test('tamaño legible', () {
      expect(
        ArchivoImagen(nombre: 'a', bytes: List.filled(93 * 1024, 0)).tamano,
        '93 KB',
      );
      expect(
        ArchivoImagen(nombre: 'a', bytes: List.filled(1536 * 1024, 0)).tamano,
        '1,5 MB',
      );
    });

    test(
      'subirImagen manda los bytes a la sesión y devuelve la ruta del servidor',
      () async {
        final ruta = await subirImagen(
          api,
          's1',
          ArchivoImagen(nombre: 'a.png', bytes: [9, 9, 9]),
        );
        expect(ruta, '/runtime/pegado/img-ab12.png');
        expect(falso.pedidos.last, 'POST /api/sessions/s1/image');
        expect(falso.ultimoCuerpo, [9, 9, 9]);
      },
    );
  });

  group('Dictado', () {
    test('grabar, parar y transcribir: queda el texto para revisar', () async {
      final g = _Grabadora();
      final d = Dictado(api, g);
      await d.iniciar();
      expect(d.etapa, EtapaDictado.grabando);
      await Future<void>.delayed(const Duration(milliseconds: 700));
      await d.detener();
      expect(d.etapa, EtapaDictado.revisando);
      expect(d.texto, 'hola desde el micrófono');
      expect(falso.pedidos, contains('POST /api/transcribe/warm'));
      expect(falso.pedidos.last, 'POST /api/transcribe');
      expect(falso.ultimoTipo, 'audio/mp4');
      expect(falso.ultimoCuerpo, [1, 2, 3, 4]);
      d.dispose();
    });

    test('sin permiso de micrófono: error claro y no graba', () async {
      final g = _Grabadora()..dePermiso = false;
      final d = Dictado(api, g);
      await d.iniciar();
      expect(d.etapa, EtapaDictado.error);
      expect(d.error, contains('micrófono'));
      expect(g.eventos, isNot(contains('iniciar')));
      d.dispose();
    });

    test(
      'un toque sin querer (muy corto) se descarta sin llamar al servidor',
      () async {
        final d = Dictado(api, _Grabadora());
        await d.iniciar();
        await d.detener();
        expect(d.etapa, EtapaDictado.listo);
        expect(falso.pedidos, isNot(contains('POST /api/transcribe')));
        d.dispose();
      },
    );

    test('la PC sin Whisper (501) lo dice', () async {
      falso.statusTranscribe = 501;
      final d = Dictado(api, _Grabadora());
      await d.iniciar();
      await Future<void>.delayed(const Duration(milliseconds: 700));
      await d.detener();
      expect(d.etapa, EtapaDictado.error);
      expect(d.error, contains('Whisper'));
      d.dispose();
    });

    test(
      'si se cierra grabando, cancela la grabación y libera el micrófono',
      () async {
        final g = _Grabadora();
        final d = Dictado(api, g);
        await d.iniciar();
        d.dispose();
        expect(
          g.eventos,
          containsAllInOrder(['iniciar', 'cancelar', 'liberar']),
        );
      },
    );
  });

  group('en la pantalla de la sesión', () {
    final sesion = Sesion(
      id: 's1',
      workspace: 'w',
      nombre: 'tester',
      perfil: 'work',
      cwd: '/x',
      tipo: 'claude',
      viva: true,
      estado: 'idle',
      detalle: '',
      esOrquestador: false,
    );

    Finder cajaChat() => find.byWidgetPredicate(
      (w) => w is TextField && w.decoration?.hintText == T.escribiAlgo,
    );
    String textoChat(WidgetTester t) =>
        t.widget<TextField>(cajaChat()).controller!.text;

    Future<_Chat> abrir(WidgetTester t, {_Grabadora? g, _Selector? sel}) async {
      final c = Controlador(api)
        ..estado = Estado(boot: 'b', workspaces: [], sesiones: [sesion]);
      final chat = _Chat(api, 's1');
      await t.pumpWidget(
        MaterialApp(
          theme: buildTheme(),
          home: PantallaSesion(
            api: api,
            controlador: c,
            sesion: sesion,
            chatDe: (_, _) => chat,
            grabadoraDe: () => g ?? _Grabadora(),
            selector: sel ?? _Selector(),
          ),
        ),
      );
      await t.pump();
      return chat;
    }

    testWidgets('dictado: grabar, parar, corregir el texto y enviar al chat', (
      t,
    ) async {
      final chat = await abrir(t);
      await t.tap(find.byTooltip(T.dictar));
      // La hoja entra con animación y el reloj de la grabación no deja que pumpAndSettle termine: se avanza a mano.
      await t.pump();
      await t.pump(const Duration(milliseconds: 500));
      expect(find.textContaining(T.grabando), findsOneWidget);
      await t.runAsync(
        () => Future<void>.delayed(const Duration(milliseconds: 700)),
      );
      // El toque y la espera van dentro de runAsync: así el pedido al servidor local nace en el reloj real (en el de la
      // prueba, el HTTP no avanza).
      await t.runAsync(() async {
        await t.tap(find.text(T.parar));
        await Future<void>.delayed(const Duration(milliseconds: 500));
      });
      await t.pumpAndSettle();
      expect(
        find.widgetWithText(TextField, 'hola desde el micrófono'),
        findsOneWidget,
      );
      await t.enterText(
        find.widgetWithText(TextField, 'hola desde el micrófono'),
        'hola corregido',
      );
      await t.pump();
      await t.tap(find.widgetWithText(FilledButton, T.enviar));
      await t.pumpAndSettle();
      expect(chat.enviados, ['hola corregido']);
      // El pedido «warm» del dictado nació en el reloj de la prueba y su límite de conexión (10 s) quedó pendiente.
      await t.pump(const Duration(seconds: 15));
    });

    testWidgets('con la hoja de dictado abierta el chat sube sobre ella', (
      t,
    ) async {
      await abrir(t);
      final antes = t.getBottomLeft(cajaChat()).dy;
      await t.tap(find.byTooltip(T.dictar));
      await t.pump();
      await t.pump(const Duration(milliseconds: 500));
      await t.pump();
      // La caja del chat (y con ella la última pregunta de Claude) queda por encima de la hoja, no tapada por ella.
      expect(t.getBottomLeft(cajaChat()).dy, lessThan(antes - 50));
      await t.tap(find.text(T.cancelar));
      await t.pumpAndSettle();
      expect(t.getBottomLeft(cajaChat()).dy, antes);
      await t.pump(const Duration(seconds: 15));
    });

    Future<void> dictarYParar(WidgetTester t) async {
      await t.tap(find.byTooltip(T.dictar));
      await t.pump();
      await t.pump(const Duration(milliseconds: 500));
      await t.runAsync(
        () => Future<void>.delayed(const Duration(milliseconds: 700)),
      );
      await t.runAsync(() async {
        await t.tap(find.text(T.parar));
        await Future<void>.delayed(const Duration(milliseconds: 500));
      });
      await t.pumpAndSettle();
    }

    testWidgets(
      'dictar con texto ya escrito: lo dictado se suma al final, sale un solo mensaje y la caja se vacía',
      (t) async {
        final chat = await abrir(t);
        await t.enterText(cajaChat(), 'ya venía escribiendo');
        await dictarYParar(t);
        expect(
          find.widgetWithText(
            TextField,
            'ya venía escribiendo hola desde el micrófono',
          ),
          findsOneWidget,
        );
        await t.tap(find.widgetWithText(FilledButton, T.enviar));
        await t.pumpAndSettle();
        expect(chat.enviados, ['ya venía escribiendo hola desde el micrófono']);
        expect(textoChat(t), isEmpty);
        await t.pump(const Duration(seconds: 15));
      },
    );

    testWidgets('dictar y cancelar: la caja del chat queda como estaba', (
      t,
    ) async {
      final chat = await abrir(t);
      await t.enterText(cajaChat(), 'ya venía escribiendo');
      await dictarYParar(t);
      await t.tap(find.text(T.descartar));
      await t.pumpAndSettle();
      expect(find.byType(BottomSheet), findsNothing);
      expect(textoChat(t), 'ya venía escribiendo');
      expect(chat.enviados, isEmpty);
      await t.pump(const Duration(seconds: 15));
    });

    testWidgets('dictado sin permiso: muestra el error y permite cancelar', (
      t,
    ) async {
      await abrir(t, g: _Grabadora()..dePermiso = false);
      await t.tap(find.byTooltip(T.dictar));
      await t.pumpAndSettle();
      expect(find.textContaining('micrófono'), findsWidgets);
      await t.tap(find.text(T.cancelar));
      await t.pumpAndSettle();
      expect(find.byType(BottomSheet), findsNothing);
    });

    testWidgets(
      'imagen: elegir, acompañar con texto y enviar escribe la ruta y el texto en el chat',
      (t) async {
        final chat = await abrir(t);
        await t.tap(find.byTooltip(T.adjuntar));
        await t.pumpAndSettle();
        await t.tap(find.text(T.galeria));
        await t.pumpAndSettle();
        expect(find.byKey(const Key('img-captura-panel.png')), findsOneWidget);
        expect(find.text(T.imagenesN(1, maxImagenes)), findsOneWidget);
        await t.enterText(
          find.widgetWithText(TextField, '').last,
          'mirá este error',
        );
        await t.runAsync(() async {
          await t.tap(find.widgetWithText(FilledButton, T.enviar));
          await Future<void>.delayed(const Duration(milliseconds: 400));
        });
        await t.pumpAndSettle();
        expect(chat.enviados, ['/runtime/pegado/img-ab12.png mirá este error']);
        expect(falso.pedidos.last, 'POST /api/sessions/s1/image');
      },
    );

    testWidgets(
      'adjuntar con texto ya escrito: la hoja arranca con ese texto y al enviar la caja se vacía',
      (t) async {
        final chat = await abrir(t);
        await t.enterText(cajaChat(), 'ya venía escribiendo esto');
        await t.tap(find.byTooltip(T.adjuntar));
        await t.pumpAndSettle();
        await t.tap(find.text(T.galeria));
        await t.pumpAndSettle();
        expect(
          t
              .widget<TextField>(find.byKey(const Key('texto-imagenes')))
              .controller!
              .text,
          'ya venía escribiendo esto',
        );
        await t.runAsync(() async {
          await t.tap(find.widgetWithText(FilledButton, T.enviar));
          await Future<void>.delayed(const Duration(milliseconds: 400));
        });
        await t.pumpAndSettle();
        // Salió un solo mensaje con la ruta y lo que ya estaba escrito, y la caja quedó limpia.
        expect(chat.enviados, [
          '/runtime/pegado/img-ab12.png ya venía escribiendo esto',
        ]);
        expect(textoChat(t), isEmpty);
      },
    );

    testWidgets(
      'adjuntar y cerrar sin enviar: lo escrito (también lo agregado en la hoja) queda en la caja del chat',
      (t) async {
        final chat = await abrir(t);
        await t.enterText(cajaChat(), 'hola');
        await t.tap(find.byTooltip(T.adjuntar));
        await t.pumpAndSettle();
        await t.tap(find.text(T.galeria));
        await t.pumpAndSettle();
        await t.enterText(
          find.byKey(const Key('texto-imagenes')),
          'hola mundo',
        );
        await t.pump();
        // Se cierra tocando fuera de la hoja.
        await t.tapAt(const Offset(10, 10));
        await t.pumpAndSettle();
        expect(find.byType(BottomSheet), findsNothing);
        expect(textoChat(t), 'hola mundo');
        expect(chat.enviados, isEmpty);
      },
    );

    testWidgets(
      'con el teclado abierto, el campo de texto de la imagen queda por encima del teclado',
      (t) async {
        await abrir(t);
        await t.tap(find.byTooltip(T.adjuntar));
        await t.pumpAndSettle();
        await t.tap(find.text(T.galeria));
        await t.pumpAndSettle();
        final campo = find.widgetWithText(TextField, '').last;
        final alto = t.view.physicalSize.height / t.view.devicePixelRatio;
        // El teclado ocupa los 300 px de abajo.
        t.view.viewInsets = const FakeViewPadding(bottom: 300);
        addTearDown(t.view.resetViewInsets);
        await t.pumpAndSettle();
        expect(
          t.getRect(campo).bottom,
          lessThanOrEqualTo(alto - 300 / t.view.devicePixelRatio),
        );
        // Y se puede enviar: el botón tampoco queda tapado.
        expect(
          t.getRect(find.widgetWithText(FilledButton, T.enviar)).bottom,
          lessThanOrEqualTo(alto - 300 / t.view.devicePixelRatio),
        );
      },
    );

    testWidgets('imagen sin texto: solo la ruta', (t) async {
      final chat = await abrir(t);
      await t.tap(find.byTooltip(T.adjuntar));
      await t.pumpAndSettle();
      await t.tap(find.text(T.camara));
      await t.pumpAndSettle();
      await t.runAsync(() async {
        await t.tap(find.widgetWithText(FilledButton, T.enviar));
        await Future<void>.delayed(const Duration(milliseconds: 400));
      });
      await t.pumpAndSettle();
      expect(chat.enviados, ['/runtime/pegado/img-ab12.png']);
    });

    testWidgets('imagen con texto: sale junto y la caja del chat queda vacía', (t) async {
      final chat = await abrir(t);
      await t.tap(find.byTooltip(T.adjuntar));
      await t.pumpAndSettle();
      await t.tap(find.text(T.camara));
      await t.pumpAndSettle();
      await t.enterText(find.byKey(const Key('texto-imagenes')), 'mirá esto');
      await t.pump();
      await t.runAsync(() async {
        await t.tap(find.widgetWithText(FilledButton, T.enviar));
        await Future<void>.delayed(const Duration(milliseconds: 400));
      });
      await t.pumpAndSettle();
      expect(chat.enviados, ['/runtime/pegado/img-ab12.png mirá esto']);
      expect(textoChat(t), '');
    });

    testWidgets(
      'un archivo (PDF): ficha con su nombre, sube por attach y va con el texto',
      (t) async {
        final sel = _Selector()
          ..doc = ArchivoImagen(nombre: 'informe.pdf', bytes: [37, 80, 68, 70]);
        final chat = await abrir(t, sel: sel);
        await t.tap(find.byTooltip(T.adjuntar));
        await t.pumpAndSettle();
        // Las tres opciones, una debajo de la otra: Archivo, Galería y Cámara.
        final y = [
          for (final k in ['archivo', 'galeria', 'camara'])
            t.getTopLeft(find.byKey(Key('adjuntar-$k'))).dy,
        ];
        expect(y[0] < y[1] && y[1] < y[2], isTrue);
        await t.tap(find.byKey(const Key('adjuntar-archivo')));
        await t.pumpAndSettle();
        expect(find.text('informe.pdf'), findsOneWidget);
        await t.enterText(
          find.byKey(const Key('texto-imagenes')),
          'resumilo en 5 puntos',
        );
        await t.pump();
        await t.runAsync(() async {
          await t.tap(find.byKey(const Key('enviar-imagenes')));
          await Future<void>.delayed(const Duration(milliseconds: 400));
        });
        await t.pumpAndSettle();
        expect(falso.pedidos, contains('POST /api/sessions/s1/attach'));
        expect(falso.pedidos.where((p) => p.endsWith('/image')), isEmpty);
        expect(chat.enviados, [
          '/runtime/pegado/ab12cd34-informe.pdf resumilo en 5 puntos',
        ]);
      },
    );

    testWidgets(
      'servidor viejo sin /attach: el error se ve dentro de la hoja',
      (t) async {
        falso.sinAttach = true;
        final sel = _Selector()
          ..doc = ArchivoImagen(nombre: 'notas.md', bytes: [35, 32, 104]);
        final chat = await abrir(t, sel: sel);
        await t.tap(find.byTooltip(T.adjuntar));
        await t.pumpAndSettle();
        await t.tap(find.byKey(const Key('adjuntar-archivo')));
        await t.pumpAndSettle();
        await t.runAsync(() async {
          await t.tap(find.byKey(const Key('enviar-imagenes')));
          await Future<void>.delayed(const Duration(milliseconds: 400));
        });
        await t.pumpAndSettle();
        expect(find.text(T.pcSinArchivos), findsOneWidget);
        expect(chat.enviados, isEmpty);
        // La hoja sigue abierta y se puede reintentar.
        expect(find.byKey(const Key('enviar-imagenes')), findsOneWidget);
      },
    );

    testWidgets('varias imágenes: se suben todas y van en un solo mensaje', (
      t,
    ) async {
      final sel = _Selector()
        ..varias = [
          for (final n in ['a', 'b', 'c', 'd'])
            ArchivoImagen(nombre: '$n.png', bytes: [1, 2, 3]),
        ];
      final chat = await abrir(t, sel: sel);
      await t.tap(find.byTooltip(T.adjuntar));
      await t.pumpAndSettle();
      await t.tap(find.text(T.galeria));
      await t.pumpAndSettle();
      expect(sel.limitePedido, maxImagenes);
      expect(find.text(T.imagenesN(4, maxImagenes)), findsOneWidget);
      await t.enterText(find.byKey(const Key('texto-imagenes')), 'comparalas');
      await t.pump();
      await t.runAsync(() async {
        await t.tap(find.byKey(const Key('enviar-imagenes')));
        await Future<void>.delayed(const Duration(milliseconds: 600));
      });
      await t.pumpAndSettle();
      expect(chat.enviados, [
        '${List.filled(4, '/runtime/pegado/img-ab12.png').join(' ')} comparalas',
      ]);
      expect(
        falso.pedidos.where((p) => p == 'POST /api/sessions/s1/image').length,
        4,
      );
    });

    testWidgets(
      'el tope es maxImagenes: «Agregar más» pide solo lo que falta',
      (t) async {
        final sel = _Selector()
          ..varias = [
            for (var i = 0; i < 4; i++)
              ArchivoImagen(nombre: 'x$i.png', bytes: [1]),
          ];
        await abrir(t, sel: sel);
        await t.tap(find.byTooltip(T.adjuntar));
        await t.pumpAndSettle();
        await t.tap(find.text(T.galeria));
        await t.pumpAndSettle();
        sel.varias = [
          for (var i = 0; i < 4; i++)
            ArchivoImagen(nombre: 'y$i.png', bytes: [1]),
        ];
        await t.tap(find.text(T.agregarMasImagenes));
        await t.pumpAndSettle();
        expect(sel.limitePedido, maxImagenes - 4);
        // Aunque el selector devuelva de más, no pasa del tope; y con el tope lleno ya no se ofrece sumar.
        expect(
          find.text(T.imagenesN(maxImagenes, maxImagenes)),
          findsOneWidget,
        );
        expect(find.text(T.agregarMasImagenes), findsNothing);
      },
    );

    testWidgets('quitar una imagen la saca de la lista', (t) async {
      final sel = _Selector()
        ..varias = [
          ArchivoImagen(nombre: 'a.png', bytes: [1]),
          ArchivoImagen(nombre: 'b.png', bytes: [1]),
        ];
      await abrir(t, sel: sel);
      await t.tap(find.byTooltip(T.adjuntar));
      await t.pumpAndSettle();
      await t.tap(find.text(T.galeria));
      await t.pumpAndSettle();
      await t.tap(
        find.descendant(
          of: find.byKey(const Key('img-a.png')),
          matching: find.byIcon(Icons.close),
        ),
      );
      await t.pump();
      expect(find.byKey(const Key('img-a.png')), findsNothing);
      expect(find.byKey(const Key('img-b.png')), findsOneWidget);
      expect(find.text(T.imagenesN(1, maxImagenes)), findsOneWidget);
    });

    testWidgets(
      'dictar en la caja de las imágenes suma el texto al que ya había',
      (t) async {
        final chat = await abrir(t);
        await t.tap(find.byTooltip(T.adjuntar));
        await t.pumpAndSettle();
        await t.tap(find.text(T.galeria));
        await t.pumpAndSettle();
        await t.enterText(find.byKey(const Key('texto-imagenes')), 'mirá esto');
        await t.pump();
        await t.tap(find.byKey(const Key('mic-grabar')));
        await t.pump();
        expect(find.byKey(const Key('mic-parar')), findsOneWidget);
        // Con la grabación en curso no se puede enviar a medias.
        expect(
          t
              .widget<FilledButton>(find.byKey(const Key('enviar-imagenes')))
              .onPressed,
          isNull,
        );
        await t.runAsync(
          () => Future<void>.delayed(const Duration(milliseconds: 700)),
        );
        await t.runAsync(() async {
          await t.tap(find.byKey(const Key('mic-parar')));
          await Future<void>.delayed(const Duration(milliseconds: 500));
        });
        await t.pump();
        expect(
          t
              .widget<TextField>(find.byKey(const Key('texto-imagenes')))
              .controller!
              .text,
          'mirá esto hola desde el micrófono',
        );
        await t.runAsync(() async {
          await t.tap(find.byKey(const Key('enviar-imagenes')));
          await Future<void>.delayed(const Duration(milliseconds: 400));
        });
        await t.pumpAndSettle();
        expect(chat.enviados, [
          '/runtime/pegado/img-ab12.png mirá esto hola desde el micrófono',
        ]);
        await t.pump(const Duration(seconds: 15));
      },
    );

    testWidgets(
      'cancelar el selector (sin imagen) deja la hoja en la elección',
      (t) async {
        await abrir(t, sel: _Selector()..img = null);
        await t.tap(find.byTooltip(T.adjuntar));
        await t.pumpAndSettle();
        await t.tap(find.text(T.camara));
        await t.pumpAndSettle();
        expect(find.text(T.galeria), findsOneWidget);
      },
    );
  });
}
