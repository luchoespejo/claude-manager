import 'dart:async';
import 'dart:io';
import 'dart:ui';

import 'package:flutter_foreground_task/flutter_foreground_task.dart';
import 'package:flutter_local_notifications/flutter_local_notifications.dart';

import 'api.dart';
import 'idioma.dart';
import 'modelos.dart';
import 'preferencias.dart';
import 'textos.dart';
import 'vigia.dart';

const _init = InitializationSettings(
  android: AndroidInitializationSettings('@mipmap/ic_launcher'),
);

AndroidNotificationDetails get _canal => AndroidNotificationDetails(
  'avisos',
  tr('Avisos de sesiones', 'Session alerts'),
  channelDescription: tr(
    'Cuando una sesión termina o necesita algo tuyo.',
    'When a session finishes or needs something from you.',
  ),
  importance: Importance.high,
  priority: Priority.high,
);

/// Botón «Permitir» o «Rechazar» de un aviso, tocado sin abrir la app. Corre en un aislado aparte, sin interfaz:
/// manda la decisión a la PC con la misma vinculación que usa la app. Si falla, el aviso vuelve con el motivo: que no
/// quede como hecho algo que no llegó.
@pragma('vm:entry-point')
Future<void> accionDeAviso(NotificationResponse r) async {
  DartPluginRegistrant.ensureInitialized();
  final partes = (r.actionId ?? '').split(':');
  if (partes.length != 2 || !const {'allow', 'deny'}.contains(partes[0])) {
    return;
  }
  await Idioma.cargarEnSegundoPlano();
  final plugin = FlutterLocalNotificationsPlugin();
  await plugin.initialize(settings: _init);
  try {
    final api = Api();
    await api.cargar();
    await api.enviar('POST', '/api/permissions/${partes[1]}', {
      'decision': partes[0],
    });
  } catch (e) {
    await plugin.show(
      id: r.id ?? 2,
      title: tr('No se pudo enviar la respuesta', 'Couldn\'t send the answer'),
      body: tr(
        'Abrí la app para responder. ($e)',
        'Open the app to answer. ($e)',
      ),
      payload: r.payload,
      notificationDetails: NotificationDetails(android: _canal),
    );
  }
}

/// Avisos con la app cerrada o en segundo plano.
///
/// Android corta las conexiones de una app que no está a la vista. Para seguir enterándose de lo que pasa en la PC, la
/// app deja un servicio en primer plano (por eso el aviso fijo «Siguiendo tus sesiones») con su propia conexión al
/// canal de eventos. Todo va entre el teléfono y la PC: no pasa por servidores de terceros ni por FCM.
class Avisos {
  static bool get disponible => Platform.isAndroid;
  static final _plugin = FlutterLocalNotificationsPlugin();

  static void preparar() {
    if (!disponible) return;
    FlutterForegroundTask.initCommunicationPort();
    FlutterForegroundTask.init(
      androidNotificationOptions: AndroidNotificationOptions(
        // Importancia mínima: Android obliga a mostrar un aviso fijo mientras el servicio corre, pero así queda
        // plegado abajo, entre los silenciosos, y no compite con los avisos de sesiones.
        channelId: 'conexion_min',
        channelName: tr('Conexión con la PC', 'Connection to the PC'),
        channelDescription: tr(
          'Aviso fijo mientras la app sigue tus sesiones.',
          'Permanent notice while the app follows your sessions.',
        ),
        channelImportance: NotificationChannelImportance.MIN,
        priority: NotificationPriority.MIN,
        onlyAlertOnce: true,
      ),
      iosNotificationOptions: const IOSNotificationOptions(
        showNotification: false,
        playSound: false,
      ),
      foregroundTaskOptions: ForegroundTaskOptions(
        eventAction: ForegroundTaskEventAction.nothing(),
        autoRunOnBoot: false,
        allowWakeLock: false,
        allowWifiLock: true,
      ),
    );
  }

  /// Del lado de la interfaz: qué hacer cuando se toca un aviso (abrir esa sesión), también si la app estaba cerrada y
  /// se abrió por tocarlo.
  static Future<void> alTocar(void Function(String sesion) abrir) async {
    if (!disponible) return;
    try {
      await _plugin.initialize(
        settings: _init,
        onDidReceiveNotificationResponse: (r) {
          if (r.payload?.isNotEmpty ?? false) abrir(r.payload!);
        },
        onDidReceiveBackgroundNotificationResponse: accionDeAviso,
      );
      final lanzo = await _plugin.getNotificationAppLaunchDetails();
      final sesion = lanzo?.notificationResponse?.payload;
      if ((lanzo?.didNotificationLaunchApp ?? false) &&
          (sesion?.isNotEmpty ?? false)) {
        abrir(sesion!);
      }
    } catch (_) {
      // sin avisos la app sigue sirviendo
    }
  }

  /// Al volver a la app los avisos ya cumplieron: se limpian para que no se acumulen.
  static Future<void> limpiar() async {
    if (!disponible) return;
    try {
      await _plugin.cancelAll();
    } catch (_) {}
  }

  /// Al abrir la app, el servicio deja de dar por pendientes las sesiones que habían terminado.
  static void visto() {
    if (!disponible) return;
    try {
      FlutterForegroundTask.sendDataToTask('visto');
    } catch (_) {}
  }

  /// Se llama cuando el teléfono ya está vinculado. Pide el permiso de notificaciones la primera vez.
  static Future<void> iniciar() async {
    if (!disponible) return;
    try {
      if (await FlutterForegroundTask.checkNotificationPermission() !=
          NotificationPermission.granted) {
        await FlutterForegroundTask.requestNotificationPermission();
      }
      if (await FlutterForegroundTask.isRunningService) return;
      await FlutterForegroundTask.startService(
        serviceId: 4318,
        serviceTypes: [ForegroundServiceTypes.remoteMessaging],
        notificationTitle: 'Claude Manager',
        notificationText: T.siguiendo,
        callback: puntoDeEntradaDeAvisos,
      );
    } catch (_) {
      // Sin avisos la app sigue sirviendo: no vale la pena frenarla por esto.
    }
  }

  static Future<void> detener() async {
    if (!disponible) return;
    try {
      await FlutterForegroundTask.stopService();
    } catch (_) {}
  }
}

/// Punto de entrada del servicio: corre en otro aislado, sin la interfaz.
@pragma('vm:entry-point')
void puntoDeEntradaDeAvisos() =>
    FlutterForegroundTask.setTaskHandler(_Servicio());

class _Servicio extends TaskHandler {
  final api = Api();
  final plugin = FlutterLocalNotificationsPlugin();
  final vigia = Vigia();
  StreamSubscription<void>? _sub;
  Timer? _reintento;
  bool _cerrado = false;
  bool _enLinea = false;
  String? _mostrado;
  Estado? _estado;
  List<Permiso> _permisos = const [];

  @override
  Future<void> onStart(DateTime timestamp, TaskStarter starter) async {
    await Idioma.cargarEnSegundoPlano();
    await plugin.initialize(
      settings: _init,
      onDidReceiveBackgroundNotificationResponse: accionDeAviso,
    );
    await api.cargar();
    _conectar();
  }

  static int _nid(String sesion) => sesion.hashCode & 0x7fffffff;

  Future<void> _conectar() async {
    if (_cerrado) return;
    if (!api.vinculada) {
      await api
          .cargar(); // puede haberse vinculado después de arrancar el servicio
      if (!api.vinculada) return _despues();
    }
    try {
      await _revisar();
      _enLinea = true;
      _fijo();
      _sub = api.eventos().listen(
        (_) => _revisar(),
        onDone: _despues,
        onError: (_) => _despues(),
        cancelOnError: true,
      );
    } catch (_) {
      _despues();
    }
  }

  void _despues() {
    if (_cerrado) return;
    _enLinea = false;
    _fijo();
    _sub?.cancel();
    _reintento?.cancel();
    _reintento = Timer(const Duration(seconds: 10), _conectar);
  }

  bool _revisando = false;
  bool _otraVez = false;

  /// Vuelve a pedir estado y permisos y muestra o retira lo que corresponda. Si llega otro aviso mientras se pide, se
  /// repite una vez al terminar, para no pisarse ni perder el último cambio.
  Future<void> _revisar() async {
    if (_revisando) {
      _otraVez = true;
      return;
    }
    _revisando = true;
    try {
      do {
        _otraVez = false;
        // Los dos pedidos a la vez: uno detrás del otro sumaban un viaje de ida y vuelta por la red móvil.
        final r = await Future.wait<Object?>([
          api.obtener(Api.rutaEstado),
          api.obtener('/api/permissions'),
        ]);
        final e = Estado.desde(r[0] as Map<String, dynamic>);
        final p = [
          for (final x in r[1] as List)
            Permiso.desde(x as Map<String, dynamic>),
        ];
        _estado = e;
        _permisos = p;
        final pref = await Preferencias.cargar(recargar: true);
        // También el idioma se pudo cambiar en la interfaz.
        await Idioma.cargarEnSegundoPlano();
        for (final a in vigia.comparar(e, p, pref)) {
          await _mostrar(a, pref);
        }
        _fijo();
      } while (_otraVez);
    } finally {
      _revisando = false;
    }
  }

  /// El aviso fijo es el único que permanece: dice si hay conexión, cuántas sesiones hay y qué pasa en cada una. Solo se
  /// vuelve a dibujar si el texto cambió, para gastar poco.
  void _fijo() {
    final titulo = _enLinea ? T.avisoConectado : T.avisoSinConexion;
    final texto = _enLinea && _estado != null
        ? vigia.resumen(_estado!, _permisos)
        : T.avisoReintentando;
    if ('$titulo\n$texto' == _mostrado) return;
    _mostrado = '$titulo\n$texto';
    FlutterForegroundTask.updateService(
      notificationTitle: titulo,
      notificationText: texto,
    ).ignore();
  }

  Future<void> _mostrar(Aviso a, Preferencias pref) async {
    try {
      if (a.tipo == TipoAviso.retirar) {
        await plugin.cancel(id: _nid(a.sesion));
        return;
      }
      // Con la app abierta ya lo estás viendo.
      if (await FlutterForegroundTask.isAppOnForeground) return;
      final cuerpo = a.cuerpo.length > 900
          ? '${a.cuerpo.substring(0, 900)}…'
          : a.cuerpo;
      // Con huella activada el aviso no trae botones: aprobar sin pasar por la huella la haría inútil.
      final botones = a.permiso != null && !pref.huellaPermisos;
      await plugin.show(
        id: _nid(a.sesion),
        title: a.titulo,
        body: a.permiso != null && pref.huellaPermisos
            ? '$cuerpo\n${T.avisoPermisosSinBotones}'
            : cuerpo,
        payload: a.sesion, // al tocarlo, la app abre esa sesión
        notificationDetails: NotificationDetails(
          android: AndroidNotificationDetails(
            _canal.channelId,
            _canal.channelName,
            channelDescription: _canal.channelDescription,
            importance: Importance.high,
            priority: Priority.high,
            // «Terminó» avisa y se retira solo: lo pendiente lo sigue diciendo el aviso fijo.
            timeoutAfter: a.tipo == TipoAviso.termino ? 30000 : null,
            // Plegado muestra una línea; desplegado, el texto completo. Antes de permitir un comando hay que poder leerlo entero.
            styleInformation: BigTextStyleInformation(
              cuerpo,
              contentTitle: a.titulo,
            ),
            actions: botones
                ? [
                    AndroidNotificationAction(
                      'allow:${a.permiso}',
                      T.permitir,
                      cancelNotification: true,
                    ),
                    AndroidNotificationAction(
                      'deny:${a.permiso}',
                      T.rechazar,
                      cancelNotification: true,
                    ),
                  ]
                : null,
          ),
        ),
      );
    } catch (_) {}
  }

  /// La app avisa que la abriste: lo que había terminado ya lo viste.
  @override
  void onReceiveData(Object data) {
    if (data == 'visto') {
      vigia.sinVer.clear();
      _fijo();
    }
  }

  @override
  void onRepeatEvent(DateTime timestamp) {}

  @override
  Future<void> onDestroy(DateTime timestamp, bool isTimeout) async {
    _cerrado = true;
    _reintento?.cancel();
    await _sub?.cancel();
  }
}
