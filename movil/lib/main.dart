import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import 'api.dart';
import 'chat.dart';
import 'avisos.dart';
import 'controlador.dart';
import 'escala_texto.dart';
import 'groq.dart';
import 'idioma.dart';
import 'modelos.dart';
import 'modelos_orq.dart';
import 'prs.dart';
import 'preferencias.dart';
import 'screens/bloqueo.dart';
import 'seguridad.dart';
import 'screens/ajustes.dart';
import 'screens/atencion.dart';
import 'screens/tarjetas.dart';
import 'screens/codigo.dart';
import 'screens/consumo.dart';
import 'screens/nueva_sesion.dart';
import 'screens/conexion.dart';
import 'screens/orq_detalle.dart';
import 'screens/prs.dart';
import 'screens/sesion.dart';
import 'textos.dart';
import 'theme.dart';

void main() async {
  WidgetsFlutterBinding.ensureInitialized();
  await TemaApp.cargar();
  await Idioma.cargar();
  Avisos.preparar();
  runApp(App(api: Api()));
}

class App extends StatefulWidget {
  const App({
    super.key,
    required this.api,
    this.fabrica,
    this.seguridad,
    this.escanear,
  });

  final Api api;

  /// Permite que las pruebas pongan una huella falsa.
  final Seguridad? seguridad;

  /// Permite que las pruebas pongan un controlador que no sale a la red.
  final Controlador Function(Api)? fabrica;

  /// Permite que las pruebas escaneen sin cámara.
  final Future<String?> Function(BuildContext)? escanear;

  @override
  State<App> createState() => _AppState();
}

class _AppState extends State<App> with WidgetsBindingObserver {
  late final Seguridad _seguridad = widget.seguridad ?? Seguridad();
  bool _lista = false;

  /// Hasta la primera huella las pestañas no se arman: al armarse piden el permiso de avisos, que taparía el de la huella.
  final _entro = ValueNotifier(false);

  bool _conHuella() =>
      widget.api.vinculada && _seguridad.preferencias.bloquearAlAbrir;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    TemaApp.elegido.addListener(_cambioTema);
    Idioma.elegido.addListener(_cambioTema);
  }

  @override
  void dispose() {
    TemaApp.elegido.removeListener(_cambioTema);
    Idioma.elegido.removeListener(_cambioTema);
    WidgetsBinding.instance.removeObserver(this);
    _entro.dispose();
    super.dispose();
  }

  // Con «sistema», el teléfono pasa de día a noche sin que la app se entere por otro lado.
  @override
  void didChangePlatformBrightness() {
    if (TemaApp.elegido.value == 'sistema') _cambioTema();
  }

  // Lo mismo con el idioma del teléfono, que se puede cambiar sin cerrar la app.
  @override
  void didChangeLocales(List<Locale>? locales) {
    if (Idioma.elegido.value != Idioma.sistema) return;
    unawaited(Idioma.aplicar());
    _cambioTema();
  }

  void _cambioTema() {
    setState(() {});
    // Los colores C.* y los textos T.* se leen al construir: hay que reconstruir también lo que no depende del tema.
    WidgetsBinding.instance.addPostFrameCallback((_) => redibujarTodo());
  }

  @override
  Widget build(BuildContext context) {
    final brillo =
        WidgetsBinding.instance.platformDispatcher.platformBrightness;
    C.usar(TemaApp.resolver(brillo));
    SystemChrome.setSystemUIOverlayStyle(
      SystemUiOverlayStyle(
        systemNavigationBarColor: C.surface,
        statusBarColor: Colors.transparent,
        statusBarIconBrightness: C.paleta.oscura
            ? Brightness.light
            : Brightness.dark,
        systemNavigationBarIconBrightness: C.paleta.oscura
            ? Brightness.light
            : Brightness.dark,
      ),
    );
    return MaterialApp(
      title: T.appNombre,
      debugShowCheckedModeBanner: false,
      theme: buildTheme(),
      builder: (_, pantallas) => Bloqueo(
        seguridad: _seguridad,
        activo: _conHuella,
        lista: _lista,
        alDestapar: () => _entro.value = true,
        child: pantallas!,
      ),
      home: Raiz(
        api: widget.api,
        fabrica: widget.fabrica,
        seguridad: _seguridad,
        escanear: widget.escanear,
        entro: _entro,
        alCargar: () {
          if (!mounted) return;
          _entro.value = !_conHuella();
          setState(() => _lista = true);
        },
      ),
    );
  }
}

/// Decide qué se ve al abrir: la conexión con la PC si todavía no se vinculó, o las pestañas.
/// Lo vinculado se guarda en el teléfono, así que solo se pide la primera vez.
class Raiz extends StatefulWidget {
  const Raiz({
    super.key,
    required this.api,
    required this.seguridad,
    required this.entro,
    required this.alCargar,
    this.fabrica,
    this.escanear,
  });

  final Api api;
  final Seguridad seguridad;
  final ValueListenable<bool> entro;

  /// Ya se leyó lo guardado en el teléfono: recién ahí se sabe si hay que pedir la huella.
  final VoidCallback alCargar;
  final Controlador Function(Api)? fabrica;
  final Future<String?> Function(BuildContext)? escanear;

  @override
  State<Raiz> createState() => _RaizState();
}

class _RaizState extends State<Raiz> {
  bool _cargada = false;
  Controlador? _controlador;
  Seguridad get _seguridad => widget.seguridad;

  @override
  void initState() {
    super.initState();
    // Lo guardado (vínculo y preferencias) se lee antes de dibujar nada: si no, la app abriría sin pedir la huella.
    Future.wait([
      widget.api.cargar(),
      Preferencias.cargar().then((p) => _seguridad.preferencias = p),
      Groq.global.cargar(),
      EscalaTexto.global.cargar(),
    ]).whenComplete(() {
      if (!mounted) return;
      setState(() => _cargada = true);
      widget.alCargar();
    });
  }

  @override
  void dispose() {
    _controlador?.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    if (!_cargada) return const Scaffold(body: SizedBox.shrink());
    if (!widget.api.vinculada) {
      return Scaffold(
        body: SafeArea(
          child: Conexion(
            api: widget.api,
            alVincular: () => setState(() {}),
            escanear: widget.escanear,
          ),
        ),
      );
    }
    // Se crea una sola vez, recién cuando hay vínculo: antes no hay a quién preguntarle nada.
    final c = _controlador ??= (widget.fabrica ?? Controlador.new)(widget.api)
      ..confirmar = _seguridad.puedeAprobar
      ..iniciar();
    return ValueListenableBuilder(
      valueListenable: widget.entro,
      builder: (_, entro, shell) =>
          entro ? shell! : const Scaffold(body: SizedBox.shrink()),
      child: Shell(
        // La clave por PC: al cambiar de host el Shell se rehace entero (pestaña, avisos y pantallas abiertas), no se
        // reutiliza con el estado de la otra.
        key: ValueKey(widget.api.base),
        api: widget.api,
        controlador: c,
        seguridad: _seguridad,
        alDesvincular: _reiniciarConexion,
        alCambiarHost: _reiniciarConexion,
        escanear: widget.escanear,
      ),
    );
  }

  /// Se llama al desvincular o al cambiar de PC. En los dos casos el controlador que había hablaba con otra PC: se apaga
  /// y se borra lo guardado de ella; el próximo `build` crea otro con la PC activa, o vuelve a la conexión si no quedó ninguna.
  void _reiniciarConexion() {
    Avisos.detener();
    _controlador?.olvidar();
    CacheDeChats.global.olvidar();
    _controlador?.dispose();
    _controlador = null;
    setState(() {});
  }
}

/// Las cuatro pestañas de la maqueta. Cada una es una pantalla propia; acá solo se elige cuál se ve.
class Shell extends StatefulWidget {
  const Shell({
    super.key,
    required this.api,
    required this.controlador,
    required this.seguridad,
    this.alDesvincular,
    this.alCambiarHost,
    this.escanear,
  });

  final Api api;
  final Controlador controlador;
  final Seguridad seguridad;
  final VoidCallback? alDesvincular;

  /// Se llama cuando se eligió o se agregó otra PC (ya quedó como activa en `api`).
  final VoidCallback? alCambiarHost;

  /// Permite que las pruebas escaneen sin cámara (al agregar otra PC desde Ajustes).
  final Future<String?> Function(BuildContext)? escanear;

  @override
  State<Shell> createState() => _ShellState();
}

class _ShellState extends State<Shell> with WidgetsBindingObserver {
  int _i = 0;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    // Los avisos con la app cerrada los da un servicio aparte; acá solo se arranca y se atiende el toque sobre un aviso.
    Avisos.iniciar();
    Avisos.alTocar(_abrirPorId);
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    super.dispose();
  }

  /// Al volver a la app, lo avisado ya se vio: se limpian los avisos y se le dice al servicio que no cuente más lo pendiente.
  @override
  void didChangeAppLifecycleState(AppLifecycleState estado) {
    if (estado == AppLifecycleState.resumed) {
      Avisos.limpiar();
      Avisos.visto();
    }
  }

  /// Un aviso trae el id de la sesión: se abre esa. Si el estado todavía no llegó (la app estaba cerrada), se lo pide.
  Future<void> _abrirPorId(String id) async {
    var s = widget.controlador.sesionPorId(id);
    if (s == null) {
      await widget.controlador.refrescar();
      s = widget.controlador.sesionPorId(id);
    }
    if (s != null && mounted) _abrir(s);
  }

  /// Abre la pantalla del orquestador (no su chat): desde ahí se ve qué espera y se llega al chat.
  void _abrirOrq(Orq o) => Navigator.of(context).push(
    MaterialPageRoute<void>(
      builder: (_) => OrqDetalle(
        api: widget.api,
        controlador: widget.controlador,
        id: o.id,
        alAbrirChat: _abrir,
      ),
    ),
  );

  void _abrir(Sesion s) => Navigator.of(context).push(
    MaterialPageRoute<void>(
      builder: (_) => PantallaSesion(
        api: widget.api,
        controlador: widget.controlador,
        sesion: s,
      ),
    ),
  );

  void _ajustes() => Navigator.of(context).push(
    MaterialPageRoute<void>(
      builder: (_) => Ajustes(
        controlador: widget.controlador,
        seguridad: widget.seguridad,
        alDesvincular: widget.alDesvincular ?? () {},
        alCambiarHost: widget.alCambiarHost ?? () {},
        escanear: widget.escanear,
      ),
    ),
  );

  /// Abre el formulario de sesión nueva y, si se creó una, la muestra enseguida.
  Future<void> _nueva() async {
    final id = await Navigator.of(context).push<String>(
      MaterialPageRoute<String>(
        builder: (_) =>
            NuevaSesion(api: widget.api, controlador: widget.controlador),
      ),
    );
    final s = id == null ? null : widget.controlador.sesionPorId(id);
    if (s != null && mounted) _abrir(s);
  }

  /// Abre el formulario de sesión para revisar un PR y, si se creó, la muestra enseguida.
  Future<void> _revisarPr(PedidoRevision pedido) async {
    final id = await Navigator.of(context).push<String>(
      MaterialPageRoute<String>(
        builder: (_) => NuevaSesion(
          api: widget.api,
          controlador: widget.controlador,
          revision: pedido,
        ),
      ),
    );
    final s = id == null ? null : widget.controlador.sesionPorId(id);
    if (s != null && mounted) _abrir(s);
  }

  /// Abre el formulario de sesión con una tarjeta de Jira ya elegida y, si se creó, la muestra enseguida.
  Future<void> _conTarjeta(String cuenta, TarjetaJira t) async {
    final id = await Navigator.of(context).push<String>(
      MaterialPageRoute<String>(
        builder: (_) => NuevaSesion(
          api: widget.api,
          controlador: widget.controlador,
          cuentaJira: cuenta,
          tarjeta: t,
        ),
      ),
    );
    final s = id == null ? null : widget.controlador.sesionPorId(id);
    if (s != null && mounted) _abrir(s);
  }

  @override
  Widget build(BuildContext context) {
    // Las pantallas reales entran de a una, en cada etapa del plan. Hasta entonces, un aviso claro.
    final paginas = <Widget>[
      Atencion(
        controlador: widget.controlador,
        alAbrir: _abrir,
        alAbrirOrq: _abrirOrq,
        alAjustes: _ajustes,
      ),
      Codigo(controlador: widget.controlador, alAbrir: _abrir),
      // PRs ocupa el lugar de Orquestadores, que hoy no se usa. Un orquestador que espera algo igual aparece en Atención.
      PestanaPrs(
        api: widget.api,
        controlador: widget.controlador,
        alRevisar: _revisarPr,
      ),
      Tarjetas(
        controlador: widget.controlador,
        alAbrirSesion: _conTarjeta,
        api: widget.api,
      ),
      Consumo(
        controlador: widget.controlador,
        seguridad: widget.seguridad,
        alDesvincular: widget.alDesvincular ?? () {},
      ),
    ];
    return Scaffold(
      body: SafeArea(
        child: IndexedStack(index: _i, children: paginas),
      ),
      floatingActionButton: _i == 1
          ? FloatingActionButton.extended(
              onPressed: _nueva,
              icon: const Icon(Icons.add),
              label: Text(T.nuevaSesion),
            )
          : null,
      bottomNavigationBar: ListenableBuilder(
        listenable: widget.controlador,
        builder: (context, _) => NavigationBar(
          selectedIndex: _i,
          onDestinationSelected: (v) => setState(() => _i = v),
          destinations: [
            NavigationDestination(
              icon: Icon(Icons.notifications_none),
              label: T.tabAtencion,
            ),
            NavigationDestination(
              icon: Icon(Icons.terminal),
              label: T.tabCodigo,
            ),
            NavigationDestination(
              icon: Icon(Icons.merge_type),
              label: T.tabPrs,
            ),
            NavigationDestination(
              icon: Icon(Icons.confirmation_number_outlined),
              label: T.tabTarjetas,
            ),
            NavigationDestination(
              icon: Icon(Icons.bar_chart),
              label: T.tabConsumo,
            ),
          ],
        ),
      ),
    );
  }
}
