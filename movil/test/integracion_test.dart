import 'dart:io';

import 'dart:convert';

import 'package:claude_manager_v3/api.dart';
import 'package:claude_manager_v3/chat.dart';
import 'package:claude_manager_v3/modelos.dart';
import 'package:claude_manager_v3/preferencias.dart';
import 'package:claude_manager_v3/vigia.dart';
import 'package:claude_manager_v3/imagen.dart';
import 'package:claude_manager_v3/controlador.dart';
import 'package:flutter_test/flutter_test.dart';

/// Prueba contra un servidor de verdad. Solo corre si se le pasa una instancia de prueba por el entorno
/// (`CPM_BASE` y `CPM_TOKEN`); sin eso se saltea, así `flutter test` sigue funcionando en cualquier máquina.
/// Nunca apuntarla al servidor que se está usando: levantar otra en otro puerto.
void main() {
  final base = Platform.environment['CPM_BASE'] ?? '';
  final token = Platform.environment['CPM_TOKEN'] ?? '';
  final salto = (base.isEmpty || token.isEmpty)
      ? 'sin CPM_BASE y CPM_TOKEN'
      : null;

  test('GET /api/state devuelve lo que la app espera leer', () async {
    final api = Api()..usarLocal(base, token);
    final j = await api.obtener('/api/state') as Map<String, dynamic>;
    final e = Estado.desde(j);
    expect(e.boot, isNotEmpty);
    expect(j['workspaces'], isA<List>());
    expect(j['sessions'], isA<List>());
    for (final s in e.sesiones) {
      expect(s.id, isNotEmpty);
      expect(['claude', 'shell'], contains(s.tipo));
      expect(
        ['idle', 'working', 'attention'],
        contains(s.estado),
        reason: 'estado desconocido: ${s.estado}',
      );
    }
  }, skip: salto);

  test('con una cookie que no es la del servidor, responde 401', () async {
    final api = Api()
      ..base = base
      ..cookie = 'cpm3=cualquiera'
      ..local = true;
    await expectLater(
      api.obtener('/api/state'),
      throwsA(isA<ApiError>().having((e) => e.status, 'status', 401)),
    );
  }, skip: salto);

  test('crear y cerrar una sesión de shell por la API', () async {
    final api = Api()..usarLocal(base, token);
    // El servidor exige una cuenta conocida incluso para un shell: se usa la primera que informe.
    final perfiles = await api.obtener('/api/profiles') as List;
    final cuenta = (perfiles.first as Map<String, dynamic>)['name'] as String;
    final creada = await api.enviar('POST', '/api/sessions', {
      'kind': 'shell',
      'cwd': Directory.systemTemp.path,
      'profile': cuenta,
    });
    final id = (creada as Map<String, dynamic>)['id'] as String;
    try {
      final e = Estado.desde(
        await api.obtener('/api/state') as Map<String, dynamic>,
      );
      expect(e.sesiones.any((s) => s.id == id && s.tipo == 'shell'), isTrue);
    } finally {
      await api.enviar('DELETE', '/api/sessions/$id');
    }
    final despues = Estado.desde(
      await api.obtener('/api/state') as Map<String, dynamic>,
    );
    expect(despues.sesiones.any((s) => s.id == id), isFalse);
  }, skip: salto);

  test('un permiso real: llega por el aviso, se ve en el controlador y al permitir el hook recibe allow', () async {
    final api = Api()..usarLocal(base, token);
    final perfiles = await api.obtener('/api/profiles') as List;
    final cuenta = (perfiles.first as Map<String, dynamic>)['name'] as String;
    final id =
        ((await api.enviar('POST', '/api/sessions', {
              'kind': 'shell',
              'cwd': Directory.systemTemp.path,
              'profile': cuenta,
            })) as Map<String, dynamic>)['id']
            as String;
    final c = Controlador(api);
    try {
      await c.iniciar();
      await _esperar(() => c.conectada);

      // Lo que haría claude: un hook que queda abierto hasta que alguien decide.
      final http = HttpClient();
      final req = await http.postUrl(Uri.parse('$base/hook'));
      req.headers.set('Authorization', 'Bearer $token');
      req.headers.set('X-Session', id);
      req.headers.contentType = ContentType.json;
      req.write(
        jsonEncode({
          'hook_event_name': 'PermissionRequest',
          'tool_name': 'Bash',
          'tool_input': {'command': 'echo prueba-movil'},
        }),
      );
      final respuesta = req.close().then((r) => utf8.decoder.bind(r).join());

      await _esperar(
        () => c.permisos.any((p) => p.sesion == id),
      ); // llegó sin pedirlo a mano: lo trajo el aviso
      final p = c.permisos.firstWhere((p) => p.sesion == id);
      expect(p.herramienta, 'Bash');
      expect(p.resumen, 'echo prueba-movil');

      await c.decidir(p, true);
      final salida = jsonDecode(
        await respuesta.timeout(const Duration(seconds: 10)),
      ) as Map<String, dynamic>;
      expect(salida['hookSpecificOutput']['decision']['behavior'], 'allow');
      expect(c.permisos.any((x) => x.id == p.id), isFalse);
      http.close();
    } finally {
      c.dispose();
      await api.enviar('DELETE', '/api/sessions/$id');
    }
  }, skip: salto);

  test(
    'el chat de una sesión sin conversación avisa que está esperando',
    () async {
      final api = Api()..usarLocal(base, token);
      final perfiles = await api.obtener('/api/profiles') as List;
      final cuenta = (perfiles.first as Map<String, dynamic>)['name'] as String;
      final id =
          ((await api.enviar('POST', '/api/sessions', {
                'kind': 'shell',
                'cwd': Directory.systemTemp.path,
                'profile': cuenta,
              })) as Map<String, dynamic>)['id']
              as String;
      final chat = Chat(api, id);
      try {
        await chat.iniciar();
        await _esperar(() => chat.cargado);
        expect(chat.conectado, isTrue);
        expect(chat.esperando, isTrue);
        expect(chat.mensajes, isEmpty);
      } finally {
        chat.dispose();
        await api.enviar('DELETE', '/api/sessions/$id');
      }
    },
    skip: salto,
  );

  test('archivos, git e historial de una carpeta real, con el esquema que la app lee', () async {
    final api = Api()..usarLocal(base, token);
    final repo = await Directory.systemTemp.createTemp('cm-movil-');
    Future<void> git(List<String> a) async {
      final r = await Process.run('git', ['-C', repo.path, ...a]);
      expect(r.exitCode, 0, reason: '${r.stderr}');
    }

    await git(['init', '-b', 'prueba']);
    await git(['config', 'user.email', 't@t']);
    await git(['config', 'user.name', 't']);
    Directory('${repo.path}/docs').createSync();
    File('${repo.path}/docs/guia.md').writeAsStringSync('# Guía\n');
    File('${repo.path}/a.txt').writeAsStringSync('uno\n');
    await git(['add', '.']);
    await git(['commit', '-m', 'primer commit']);
    File('${repo.path}/a.txt').writeAsStringSync('uno\ndos\n');
    File('${repo.path}/nuevo.txt').writeAsStringSync('nuevo\n');

    final perfiles = await api.obtener('/api/profiles') as List;
    final cuenta = (perfiles.first as Map<String, dynamic>)['name'] as String;
    final id =
        ((await api.enviar('POST', '/api/sessions', {
              'kind': 'shell',
              'cwd': repo.path,
              'profile': cuenta,
            })) as Map<String, dynamic>)['id']
            as String;
    try {
      final base0 = '/api/sessions/$id';
      // Archivos
      final raiz =
          await api.obtener('$base0/files?path=') as Map<String, dynamic>;
      final nombres = [
        for (final e in raiz['entries'] as List)
          '${(e as Map)['name']}${e['dir'] == true ? '/' : ''}',
      ];
      expect(nombres, [
        'docs/',
        'a.txt',
        'nuevo.txt',
      ]); // carpetas primero; .git no aparece
      expect(
        await api.obtenerTexto(
          '$base0/file?path=${Uri.encodeQueryComponent('docs/guia.md')}',
        ),
        '# Guía\n',
      );
      await expectLater(
        api.obtenerTexto(
          '$base0/file?path=${Uri.encodeQueryComponent('../../etc/passwd')}',
        ),
        throwsA(isA<ApiError>()),
      );
      // Git
      final estado = await api.obtener('$base0/git') as Map<String, dynamic>;
      final grafo = await api.obtener(
        '$base0/git/graph?limit=15',
      ) as Map<String, dynamic>;
      final g = EstadoGit.desde(estado, grafo);
      expect(g.hayRepo, isTrue);
      expect(g.rama, 'prueba');
      expect(g.commits.single.asunto, 'primer commit');
      final a = g.cambios.firstWhere((c) => c.ruta == 'a.txt');
      expect(a.modoDiff, 'worktree');
      expect(
        g.cambios.firstWhere((c) => c.ruta == 'nuevo.txt').modoDiff,
        'untracked',
      );
      final diff = await api.obtenerTexto(
        '$base0/git/diff?path=a.txt&mode=${a.modoDiff}',
      );
      expect(diff, contains('+dos'));
      final nuevo = await api.obtenerTexto(
        '$base0/git/diff?path=nuevo.txt&mode=untracked',
      );
      expect(nuevo, contains('+nuevo'));
      final commit = await api.obtenerTexto(
        '$base0/git/diff?mode=commit&hash=${g.commits.single.hash}',
      );
      expect(commit, contains('guia.md'));
      // Historial: un shell no tiene conversaciones de Claude, pero el esquema es una lista
      expect(await api.obtener('$base0/chats'), isA<List>());
    } finally {
      await api.enviar('DELETE', '/api/sessions/$id');
      repo.deleteSync(recursive: true);
    }
  }, skip: salto);

  test('imagen: se sube a la PC y queda un archivo; el audio lo transcribe o avisa que falta Whisper', () async {
    final api = Api()..usarLocal(base, token);
    final perfiles = await api.obtener('/api/profiles') as List;
    final cuenta = (perfiles.first as Map<String, dynamic>)['name'] as String;
    final id =
        ((await api.enviar('POST', '/api/sessions', {
              'kind': 'shell',
              'cwd': Directory.systemTemp.path,
              'profile': cuenta,
            })) as Map<String, dynamic>)['id']
            as String;
    try {
      // PNG de 1x1 píxel: el servidor reconoce el tipo por los primeros bytes, no por el nombre.
      final png = base64Decode(
        'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==',
      );
      final ruta = await subirImagen(
        api,
        id,
        ArchivoImagen(nombre: 'x.png', bytes: png),
      );
      expect(ruta, endsWith('.png'));
      expect(File(ruta).existsSync(), isTrue);
      expect(File(ruta).readAsBytesSync(), png);
      File(ruta).deleteSync();
      // Algo que no es una imagen se rechaza.
      await expectLater(
        subirImagen(
          api,
          id,
          ArchivoImagen(nombre: 'x.txt', bytes: utf8.encode('hola')),
        ),
        throwsA(isA<ApiError>().having((e) => e.status, 'status', 415)),
      );
      // Audio: sin Whisper, 501; con Whisper, un texto. Un audio vacío no es válido.
      await expectLater(
        api.enviarBytes('/api/transcribe', const [], 'audio/mp4'),
        throwsA(isA<ApiError>()),
      );
    } finally {
      await api.enviar('DELETE', '/api/sessions/$id');
    }
  }, skip: salto);

  test('acciones de sesión: renombrar, mover, reiniciar y cerrar, vistas por el controlador', () async {
    final api = Api()..usarLocal(base, token);
    final c = Controlador(api);
    final perfiles = await api.obtener('/api/profiles') as List;
    final cuenta = (perfiles.first as Map<String, dynamic>)['name'] as String;
    final id =
        ((await api.enviar('POST', '/api/sessions', {
              'kind': 'shell',
              'cwd': Directory.systemTemp.path,
              'profile': cuenta,
            })) as Map<String, dynamic>)['id']
            as String;
    try {
      await c.refrescar();
      expect(c.sesionPorId(id), isNotNull);
      await c.renombrar(id, 'nombre desde el celular');
      expect(c.sesionPorId(id)!.nombre, 'nombre desde el celular');
      final otro = c.estado!.workspaces.where(
        (w) => w.id != c.sesionPorId(id)!.workspace,
      );
      if (otro.isNotEmpty) {
        await c.moverA(id, otro.first.id);
        expect(c.sesionPorId(id)!.workspace, otro.first.id);
      }
      await c.reiniciar(id);
      expect(c.sesionPorId(id)!.viva, isTrue);
      await c.cerrar(id);
      expect(c.sesionPorId(id), isNull);
    } finally {
      try {
        await api.enviar('DELETE', '/api/sessions/$id');
      } on ApiError {
        // ya estaba cerrada
      }
    }
  }, skip: salto);

  test('formulario de sesión nueva: cuentas, consumo, carpetas y modelos con el esquema que la app lee, y crear', () async {
    final api = Api()..usarLocal(base, token);
    final c = Controlador(api);
    await c.refrescar();
    expect(c.cuentas, isNotEmpty);
    expect(
      c.cuentas.every((x) => x.nombre.isNotEmpty && x.etiqueta.isNotEmpty),
      isTrue,
    );
    // El consumo puede estar vacío en una PC sin uso reciente; si hay datos, deben leerse sin romper.
    for (final e in c.consumo.entries) {
      expect(e.value.cincoHoras?.pct ?? 0, inInclusiveRange(0, 100));
    }
    final dirs = await api.obtener('/api/dirs') as Map<String, dynamic>;
    expect(dirs['path'], isA<String>());
    expect(dirs['dirs'], isA<List>());
    expect(dirs['recent'], isA<List>());
    final hijo = await api.obtener(
      '/api/dirs?path=${Uri.encodeQueryComponent(Directory.systemTemp.path)}',
    ) as Map<String, dynamic>;
    expect(hijo['path'], Directory.systemTemp.path);
    final cuenta = c.cuentas.first.nombre;
    final modelos = await api.obtener(
      '/api/profiles/$cuenta/models',
    ) as Map<String, dynamic>;
    expect(
      (modelos['models'] as List).every(
        (m) => (m as Map)['value'] is String && m['label'] is String,
      ),
      isTrue,
    );
    // El formulario lee el catálogo completo (descripción, contexto, niveles de pensamiento) con CatalogoModelos.
    final catalogo = CatalogoModelos.desde(modelos);
    expect(catalogo.modelos, isNotEmpty);
    expect(catalogo.modelos.every((m) => m.etiqueta.isNotEmpty), isTrue);
    for (final m in catalogo.modelos) {
      expect(m.esfuerzos.every(nivelesDePensamiento.containsKey), isTrue);
    }
    // Plan y correo de la cuenta. Si la cuenta no tiene sesión iniciada, el servidor puede responder 502: no es un fallo.
    try {
      final info = InfoCuenta.desde(
        await api.obtener('/api/profiles/$cuenta/auth') as Map<String, dynamic>,
      );
      expect(info.linea, isA<String>());
    } on ApiError catch (e) {
      expect(e.status, 502);
    }
    // Crear una terminal (sin gastar tokens) con los mismos campos que manda el formulario.
    final j = await api.enviar('POST', '/api/sessions', {
      'kind': 'shell',
      'profile': cuenta,
      'cwd': Directory.systemTemp.path,
      'name': 'prueba-formulario',
      'runtime': 'lean',
      'fullscreen': false,
    }) as Map<String, dynamic>;
    try {
      await c.refrescar();
      expect(c.sesionPorId(j['id'] as String)?.tipo, 'shell');
    } finally {
      await api.enviar('DELETE', '/api/sessions/${j['id']}');
    }
    // Una carpeta que no existe se rechaza con un mensaje que la app puede mostrar.
    await expectLater(
      api.enviar('POST', '/api/sessions', {
        'kind': 'shell',
        'profile': cuenta,
        'cwd': '/no/existe/jamas',
      }),
      throwsA(
        isA<ApiError>().having(
          (e) => e.message,
          'message',
          contains('carpeta'),
        ),
      ),
    );
  }, skip: salto);

  test('velocidad: el estado liviano no trae workers, y lo grande llega comprimido y la app lo lee igual', () async {
    final api = Api()..usarLocal(base, token);
    final lite = await api.obtener(Api.rutaEstado) as Map<String, dynamic>;
    expect(lite['jobs'], isEmpty);
    expect(lite['runs'], isEmpty);
    expect(lite['sessions'], isA<List>());
    final completo = await api.obtener('/api/state') as Map<String, dynamic>;
    expect(completo['jobs'], isA<List>());
    // Con Accept-Encoding el servidor comprime el HTML (es grande); sin él, no.
    final http = HttpClient()..autoUncompress = false;
    try {
      Future<HttpClientResponse> pedir(String? aceptar) async {
        final req = await http.getUrl(Uri.parse('$base/'));
        req.headers.set(HttpHeaders.cookieHeader, api.cookie);
        if (aceptar != null) {
          req.headers.set(HttpHeaders.acceptEncodingHeader, aceptar);
        }
        return req.close();
      }

      final con = await pedir('gzip');
      expect(con.headers.value(HttpHeaders.contentEncodingHeader), 'gzip');
      final comprimido = await con.fold<int>(0, (n, b) => n + b.length);
      final sin = await pedir(
        'identity',
      ); // Dart agrega gzip solo si no se le dice otra cosa
      expect(sin.headers.value(HttpHeaders.contentEncodingHeader), isNull);
      final plano = await sin.fold<int>(0, (n, b) => n + b.length);
      expect(comprimido, lessThan(plano ~/ 2));
    } finally {
      http.close(force: true);
    }
    // El cliente de la app (que descomprime solo) lo lee como texto normal.
    final html = await api.obtenerTexto('/');
    expect(html.toLowerCase(), contains('<html'));
  }, skip: salto);

  test(
    'el vigía avisa de un permiso real y lo retira cuando se resuelve',
    () async {
      final api = Api()..usarLocal(base, token);
      final perfiles = await api.obtener('/api/profiles') as List;
      final cuenta = (perfiles.first as Map<String, dynamic>)['name'] as String;
      final id =
          ((await api.enviar('POST', '/api/sessions', {
                'kind': 'shell',
                'cwd': Directory.systemTemp.path,
                'profile': cuenta,
              })) as Map<String, dynamic>)['id']
              as String;
      final vigia = Vigia();
      final pref = Preferencias();
      Future<List<Aviso>> foto() async {
        final e = Estado.desde(
          await api.obtener('/api/state') as Map<String, dynamic>,
        );
        final p = [
          for (final x in await api.obtener('/api/permissions') as List)
            Permiso.desde(x as Map<String, dynamic>),
        ];
        return vigia.comparar(e, p, pref);
      }

      final http = HttpClient();
      try {
        expect(await foto(), isEmpty); // punto de partida
        final req = await http.postUrl(Uri.parse('$base/hook'));
        req.headers.set('Authorization', 'Bearer $token');
        req.headers.set('X-Session', id);
        req.headers.contentType = ContentType.json;
        req.write(
          jsonEncode({
            'hook_event_name': 'PermissionRequest',
            'tool_name': 'Bash',
            'tool_input': {'command': 'echo vigia'},
          }),
        );
        final respuesta = req.close().then((r) => utf8.decoder.bind(r).join());

        late Aviso aviso;
        for (var i = 0; i < 100; i++) {
          final a = (await foto()).where(
            (x) => x.tipo == TipoAviso.permiso && x.sesion == id,
          );
          if (a.isNotEmpty) {
            aviso = a.first;
            break;
          }
          await Future<void>.delayed(const Duration(milliseconds: 30));
        }
        expect(aviso.cuerpo, 'Bash: echo vigia');
        expect(aviso.permiso, isNotNull);
        expect(await foto(), isEmpty); // el mismo permiso no avisa dos veces

        await api.enviar('POST', '/api/permissions/${aviso.permiso}', {
          'decision': 'deny',
        });
        await respuesta.timeout(const Duration(seconds: 10));
        final despues = await foto();
        expect(
          despues.any((x) => x.tipo == TipoAviso.retirar && x.sesion == id),
          isTrue,
        );
      } finally {
        http.close();
        await api.enviar('DELETE', '/api/sessions/$id');
      }
    },
    skip: salto,
  );
}

Future<void> _esperar(bool Function() cond) async {
  for (var i = 0; i < 100; i++) {
    if (cond()) return;
    await Future<void>.delayed(const Duration(milliseconds: 100));
  }
  fail('no pasó lo esperado a tiempo');
}
