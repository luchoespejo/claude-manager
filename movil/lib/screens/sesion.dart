import 'package:flutter/material.dart';
import 'package:flutter/rendering.dart' show ScrollCacheExtent;
import 'package:flutter/services.dart';
import 'package:flutter_markdown_plus/flutter_markdown_plus.dart';
import 'package:markdown/markdown.dart' as md;

import '../api.dart';
import '../chat.dart';
import '../escala_texto.dart';
import '../enlaces.dart';
import '../groq.dart';
import '../indicador_actividad.dart';
import '../controlador.dart';
import '../modelos.dart';
import '../textos.dart';
import '../theme.dart';
import '../dictado.dart';
import '../imagen.dart';
import 'aviso_arranque.dart';
import 'hoja_con_teclado.dart';
import 'hoja_dictado.dart';
import 'tareas.dart';
import 'hoja_imagen.dart';
import 'hoja_permiso.dart';
import 'menu_sesion.dart';
import 'consumo.dart' show colorDeUso;
import 'panel_uso.dart';
import 'sesion_archivos.dart';
import 'sesion_enlaces.dart';
import 'sesion_git.dart';
import 'selector_comandos.dart';
import 'sesion_historial.dart';

/// Una sesión por dentro: arriba su nombre y atrás, y las pestañas internas Chat, Archivos, Git e Historial.
/// Archivos, Git e Historial son de solo lectura: todo lo que cambia algo se pide en el chat.
class PantallaSesion extends StatefulWidget {
  const PantallaSesion({
    super.key,
    required this.api,
    required this.controlador,
    required this.sesion,
    this.chatDe,
    this.grabadoraDe,
    this.selector,
  });

  final Api api;
  final Controlador controlador;
  final Sesion sesion;

  /// Permiten que las pruebas pongan un micrófono y una galería falsos.
  final Grabadora Function()? grabadoraDe;
  final Selector? selector;

  /// Permite que las pruebas pongan un chat que no sale a la red.
  final Chat Function(Api, String)? chatDe;

  @override
  State<PantallaSesion> createState() => _PantallaSesionState();
}

class _PantallaSesionState extends State<PantallaSesion> {
  /// Panel de consumo y contexto bajo el título; cerrado al entrar para no robar lugar al chat.
  bool _usoAbierto = false;

  late final Chat _chat = (widget.chatDe ?? _chatReal)(
    widget.api,
    widget.sesion.id,
  )..iniciar();

  static Chat _chatReal(Api api, String id) =>
      Chat(api, id, cache: CacheDeChats.global);

  /// Nombre de la carpeta de la sesión, para el recorrido de archivos.
  String get _raiz {
    final partes = widget.sesion.cwd.split('/').where((p) => p.isNotEmpty);
    return partes.isEmpty ? widget.sesion.nombre : partes.last;
  }

  @override
  void dispose() {
    _chat.dispose();
    super.dispose();
  }

  /// La sesión como está ahora en la PC (el nombre o el estado pueden haber cambiado desde que se abrió la pantalla).
  Sesion get _sesion =>
      widget.controlador.sesionPorId(widget.sesion.id) ?? widget.sesion;

  /// Color del puntito del título si el contexto o algún límite de la cuenta pasa del 70 %; null si todo está tranquilo.
  Color? _usoAlto(Controlador c) {
    final u = c.consumo[_sesion.perfil];
    var max = (_sesion.contexto ?? 0).toDouble();
    for (final v in [u?.cincoHoras, u?.semana]) {
      if (v == null) continue;
      final vencida = v.renueva != null && v.renueva!.isBefore(DateTime.now());
      if (!vencida && v.pct > max) max = v.pct;
    }
    return max >= 70 ? colorDeUso(max) : null;
  }

  Future<void> _menu() async {
    final nav = Navigator.of(context);
    final r = await mostrarMenuSesion(
      context,
      widget.controlador,
      _sesion,
      tecla: _chat.tecla,
    );
    if (!mounted) return;
    switch (r.resultado) {
      case ResultadoMenu.cerrada:
        nav.pop();
      case ResultadoMenu.bifurcada:
        final nueva = widget.controlador.sesionPorId(r.sesionNueva ?? '');
        if (nueva != null) {
          nav.pushReplacement(
            MaterialPageRoute<void>(
              builder: (_) => PantallaSesion(
                api: widget.api,
                controlador: widget.controlador,
                sesion: nueva,
                chatDe: widget.chatDe,
                grabadoraDe: widget.grabadoraDe,
                selector: widget.selector,
              ),
            ),
          );
        }
      case ResultadoMenu.nada:
        break;
    }
  }

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    return DefaultTabController(
      length: 6,
      child: Scaffold(
        body: SafeArea(
          child: Column(
            children: [
              Padding(
                padding: const EdgeInsets.fromLTRB(4, 6, 2, 0),
                child: Row(
                  children: [
                    IconButton(
                      tooltip: T.volver,
                      onPressed: () => Navigator.of(context).maybePop(),
                      icon: const Icon(Icons.arrow_back),
                      constraints: const BoxConstraints(
                        minWidth: 48,
                        minHeight: 48,
                      ),
                    ),
                    Expanded(
                      child: ListenableBuilder(
                        listenable: widget.controlador,
                        builder: (context, _) {
                          final ws = widget.controlador.nombreDeWorkspace(
                            _sesion.workspace,
                          );
                          // Un puntito avisa de reojo, con el panel cerrado, que algo anda alto.
                          final alto = _usoAlto(widget.controlador);
                          return Semantics(
                            button: true,
                            label: _usoAbierto ? T.ocultarUso : T.verUso,
                            child: InkWell(
                              borderRadius: BorderRadius.circular(8),
                              onTap: () =>
                                  setState(() => _usoAbierto = !_usoAbierto),
                              child: ConstrainedBox(
                                constraints: const BoxConstraints(
                                  minHeight: 48,
                                ),
                                child: Row(
                                  children: [
                                    Expanded(
                                      child: Column(
                                        mainAxisAlignment:
                                            MainAxisAlignment.center,
                                        crossAxisAlignment:
                                            CrossAxisAlignment.start,
                                        children: [
                                          Text(
                                            _sesion.rotulo,
                                            overflow: TextOverflow.ellipsis,
                                            style: tt.titleMedium,
                                          ),
                                          // El chevron va en la segunda línea, pegado al workspace: todo el título abre el panel.
                                          Row(
                                            children: [
                                              if (ws != null)
                                                Flexible(
                                                  child: Text(
                                                    ws,
                                                    overflow:
                                                        TextOverflow.ellipsis,
                                                    style: tt.bodySmall,
                                                  ),
                                                ),
                                              if (alto != null && !_usoAbierto)
                                                Container(
                                                  width: 8,
                                                  height: 8,
                                                  margin: const EdgeInsets.only(
                                                    left: 8,
                                                  ),
                                                  decoration: BoxDecoration(
                                                    color: alto,
                                                    shape: BoxShape.circle,
                                                  ),
                                                ),
                                              Icon(
                                                _usoAbierto
                                                    ? Icons.expand_less
                                                    : Icons.expand_more,
                                                size: 18,
                                                color: C.mute,
                                              ),
                                            ],
                                          ),
                                        ],
                                      ),
                                    ),
                                    EtiquetaActividad(
                                      controlador: widget.controlador,
                                      sesionId: _sesion.id,
                                    ),
                                  ],
                                ),
                              ),
                            ),
                          );
                        },
                      ),
                    ),
                    IconButton(
                      tooltip: T.mas,
                      onPressed: _menu,
                      icon: const Icon(Icons.more_vert),
                      constraints: const BoxConstraints(
                        minWidth: 48,
                        minHeight: 48,
                      ),
                    ),
                  ],
                ),
              ),
              // Con el teclado abierto el panel se esconde (vuelve solo al cerrarlo): abierto, ocupa tanto que la caja de texto
              // quedaba debajo del teclado. Y nunca pasa del 45 % de la pantalla: si es más alto, se desplaza.
              if (_usoAbierto && MediaQuery.viewInsetsOf(context).bottom == 0)
                ConstrainedBox(
                  constraints: BoxConstraints(
                    maxHeight: MediaQuery.sizeOf(context).height * 0.45,
                  ),
                  child: SingleChildScrollView(
                    child: ListenableBuilder(
                      listenable: widget.controlador,
                      builder: (context, _) => PanelUso(
                        sesion: _sesion,
                        consumo: widget.controlador.consumo[_sesion.perfil],
                      ),
                    ),
                  ),
                ),
              TabBar(
                // Cinco pestañas no entran en un celular angosto o con letra grande: se desplazan en vez de cortarse.
                isScrollable: true,
                tabAlignment: TabAlignment.start,
                dividerColor: C.line,
                indicatorColor: C.accent,
                labelColor: C.accent,
                unselectedLabelColor: C.mute,
                labelStyle: TextStyle(fontSize: 12),
                tabs: [
                  Tab(text: T.tabChat),
                  Tab(text: T.tabArchivos),
                  Tab(text: T.tabEnlaces),
                  Tab(text: T.tabGit),
                  Tab(text: T.tabHistorial),
                  Tab(text: T.tabTareas),
                ],
              ),
              Expanded(
                child: TabBarView(
                  physics: const NeverScrollableScrollPhysics(), // deslizar el chat no tiene que cambiar de pestaña
                  children: [
                    VistaChat(
                      chat: _chat,
                      controlador: widget.controlador,
                      sesionId: widget.sesion.id,
                      alCerrar: () => Navigator.of(context).maybePop(),
                      api: widget.api,
                      grabadoraDe: widget.grabadoraDe ?? GrabadoraReal.new,
                      selector: widget.selector ?? SelectorReal(),
                    ),
                    Archivos(
                      api: widget.api,
                      sesionId: widget.sesion.id,
                      raiz: _raiz,
                      cwd: widget.sesion.cwd,
                    ),
                    PestanaEnlaces(
                      api: widget.api,
                      chat: _chat,
                      sesion: widget.sesion,
                    ),
                    PestanaGit(
                      api: widget.api,
                      sesionId: widget.sesion.id,
                      avisos: widget.controlador,
                    ),
                    Historial(api: widget.api, sesion: widget.sesion),
                    PestanaTareas(
                      controlador: widget.controlador,
                      workspaceId: widget.sesion.workspace,
                    ),
                  ],
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

/// Mensajes y caja de texto. La lista va «al revés» (el último mensaje abajo y pegado): así, cuando llega uno nuevo
/// se ve solo, sin calcular scroll, y si la persona subió a leer algo no la saltea.
class VistaChat extends StatefulWidget {
  const VistaChat({
    super.key,
    required this.chat,
    required this.controlador,
    required this.sesionId,
    this.alCerrar,
    this.api,
    this.grabadoraDe,
    this.selector,
  });

  final Chat chat;

  /// Sin estos tres no hay micrófono ni adjuntos (las pruebas del chat solo pasan lo que usan).
  final Api? api;
  final Grabadora Function()? grabadoraDe;
  final Selector? selector;
  final Controlador controlador;
  final String sesionId;

  /// Se llama después de cerrar la sesión desde el panel de «detenida».
  final VoidCallback? alCerrar;

  @override
  State<VistaChat> createState() => _VistaChatState();
}

class _VistaChatState extends State<VistaChat> {
  final _texto = TextEditingController();

  /// La lista va «al revés»: el offset 0 es el último mensaje. Si se subió a leer, aparece el botón para volver abajo.
  final _scroll = ScrollController();
  final _lejosDelFinal = ValueNotifier<bool>(false);

  /// Skills y comandos de la sesión: se piden la primera vez que se escribe «/» y se recuerdan.
  List<Comando>? _comandos;
  bool _comandosError = false;
  bool _pidiendoComandos = false;

  @override
  void initState() {
    super.initState();
    widget.chat.sesionOcupada = () => _trabajando;
    _texto.addListener(_alEscribir);
    _scroll.addListener(_alDesplazar);
  }

  @override
  void dispose() {
    widget.chat.sesionOcupada = null;
    _texto.removeListener(_alEscribir);
    _texto.dispose();
    _scroll.dispose();
    _lejosDelFinal.dispose();
    super.dispose();
  }

  void _alDesplazar() {
    final lejos = _scroll.hasClients && _scroll.offset > 400;
    if (lejos != _lejosDelFinal.value) _lejosDelFinal.value = lejos;
  }

  void _irAlFinal() => _scroll.animateTo(
    0,
    duration: const Duration(milliseconds: 250),
    curve: Curves.easeOut,
  );

  /// Lo escrito empieza con «/» y todavía no tiene espacio: la propia caja es el buscador de skills y comandos.
  bool get _buscandoComando =>
      widget.api != null && RegExp(r'^/\S*$').hasMatch(_texto.text);

  void _alEscribir() {
    if (_buscandoComando && _comandos == null && !_pidiendoComandos) {
      _pedirComandos();
    }
    // La lista sigue lo que se escribe (y desaparece al poner un espacio o borrar la barra).
    if (mounted) setState(() {});
  }

  Future<void> _pedirComandos() async {
    _pidiendoComandos = true;
    try {
      final r = await widget.api!.obtener(
        '/api/m/commands?sid=${Uri.encodeQueryComponent(widget.sesionId)}',
      );
      if (!mounted) return;
      setState(() {
        _comandos = [
          for (final c in (r as List? ?? const []))
            Comando.desde(c as Map<String, dynamic>),
        ];
        _comandosError = false;
      });
    } catch (_) {
      // Se muestra el aviso y se vuelve a intentar la próxima vez que se escriba «/».
      if (mounted) setState(() => _comandosError = true);
    } finally {
      _pidiendoComandos = false;
    }
  }

  void _elegirComando(Comando c) {
    final t = '/${c.nombre} ';
    _texto.value = TextEditingValue(
      text: t,
      selection: TextSelection.collapsed(offset: t.length),
    );
  }

  /// Con [ya] se manda de golpe (Ctrl+X Ctrl+S) en vez de dejarlo en la cola de Claude.
  void _enviar({bool ya = false}) {
    if (_texto.text.trim().isEmpty) return;
    if (widget.chat.enviar(_texto.text, ya: ya)) {
      _texto.clear();
    } else {
      // El texto se conserva: perder lo que se escribió por un corte de red es peor que el aviso.
      ScaffoldMessenger.of(context)
          .showSnackBar(const SnackBar(content: Text(T.noSeEnvio)));
    }
  }

  /// Devuelve a la caja un mensaje que no se confirmó, para corregirlo sin escribirlo de nuevo. Si ya había algo escrito, el
  /// mensaje recuperado va primero y lo escrito queda debajo: no se pierde ninguna de las dos cosas.
  void _editar(int i) {
    final recuperado = widget.chat.tomarEnviado(i);
    if (recuperado == null) return;
    final actual = _texto.text;
    final nuevo = actual.trim().isEmpty ? recuperado : '$recuperado\n$actual';
    _texto.value = TextEditingValue(
      text: nuevo,
      selection: TextSelection.collapsed(offset: nuevo.length),
    );
  }

  bool get _trabajando {
    for (final s in widget.controlador.estado?.sesiones ?? const <Sesion>[]) {
      if (s.id == widget.sesionId) return s.estado == 'working';
    }
    return false;
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: Listenable.merge([widget.chat, widget.controlador]),
    builder: (context, _) {
      final chat = widget.chat;
      final tt = Theme.of(context).textTheme;
      return ValueListenableBuilder<double>(
        valueListenable: altoHojaAbierta,
        // Con una hoja de dictado o de adjuntos abierta, el chat sube por encima de ella (ver altoHojaAbierta).
        // Tope: si la hoja es muy alta (varias imágenes), el chat conserva parte del espacio en vez de desbordar.
        builder: (_, alto, columna) => LayoutBuilder(
          builder: (_, caja) => Padding(
            padding: EdgeInsets.only(
              bottom: alto.clamp(0, caja.maxHeight * 0.55),
            ),
            child: columna,
          ),
        ),
        child: Column(
          children: [
            if (!chat.conectado) _Aviso(T.reconectando, C.warn),
            if (chat.bloqueo != null && chat.bloqueo!.isNotEmpty)
              _Aviso(chat.bloqueo!, C.bad),
            if (chat.mensajes.isEmpty && chat.esperando)
              AvisoArranque(
                api: widget.controlador.api,
                sesionId: widget.sesionId,
                cwd:
                    widget.controlador.estado?.sesiones
                        .where((s) => s.id == widget.sesionId)
                        .firstOrNull
                        ?.cwd ??
                    '',
              ),
            Expanded(
              child: !chat.cargado
                  ? const Center(
                      child: CircularProgressIndicator(strokeWidth: 2),
                    )
                  : chat.mensajes.isEmpty
                  ? Center(
                      child: Text(
                        chat.esperando
                            ? T.esperandoConversacion
                            : T.sinConversacion,
                        style: tt.bodySmall,
                      ),
                    )
                  : EscalaTexto.aplicar(
                      hijo: (_) => Stack(
                        children: [
                          Positioned.fill(
                            child: ListView.builder(
                              controller: _scroll,
                              reverse: true,
                              padding: const EdgeInsets.fromLTRB(
                                14,
                                10,
                                14,
                                10,
                              ),
                              // Los mensajes miden distinto (Markdown) y Flutter estima la altura de los que no dibujó: al subir y
                              // medirlos corregía el total y la lista pegaba un salto. Construir bastante más adelante los mide
                              // antes de que lleguen a la pantalla.
                              scrollCacheExtent: const ScrollCacheExtent.pixels(
                                3000,
                              ),
                              itemCount: chat.mensajes.length,
                              // Clave por mensaje: si la lista cambia (llega uno nuevo, se recarga el historial) cada burbuja
                              // conserva su lugar en vez de reconstruirse por posición.
                              findChildIndexCallback: (k) {
                                if (k is! ValueKey<String>) return null;
                                final i = chat.mensajes.indexWhere(
                                  (m) => 'm-${m.id}' == k.value,
                                );
                                return i < 0
                                    ? null
                                    : chat.mensajes.length - 1 - i;
                              },
                              itemBuilder: (_, i) {
                                final m =
                                    chat.mensajes[chat.mensajes.length - 1 - i];
                                return Burbuja(m, key: ValueKey('m-${m.id}'));
                              },
                            ),
                          ),
                          Positioned(
                            right: 12,
                            bottom: 8,
                            child: ValueListenableBuilder<bool>(
                              valueListenable: _lejosDelFinal,
                              builder: (_, lejos, _) => lejos
                                  ? FloatingActionButton.small(
                                      key: const Key('ir-al-final'),
                                      tooltip: T.irAlFinal,
                                      heroTag: null,
                                      backgroundColor: C.raised,
                                      foregroundColor: C.fg,
                                      onPressed: _irAlFinal,
                                      child: const Icon(Icons.arrow_downward),
                                    )
                                  : const SizedBox.shrink(),
                            ),
                          ),
                        ],
                      ),
                    ),
            ),
            for (var i = 0; i < chat.enEnvio.length; i++)
              _Enviado(
                enviado: chat.enEnvio[i],
                alDescartar: () => chat.descartarEnviado(i),
                alReintentar: () => chat.reintentarEnviado(i),
                alEditar: () => _editar(i),
              ),
            for (var i = 0; i < chat.pendientes.length; i++)
              _Pendiente(
                texto: chat.pendientes[i],
                alDescartar: () => chat.descartar(i),
              ),
            for (final p in widget.controlador.permisos.where(
              (p) => p.sesion == widget.sesionId,
            ))
              _AvisoPedido(controlador: widget.controlador, permiso: p),
            if (widget.controlador.sesionPorId(widget.sesionId)?.viva == false)
              _Detenida(
                controlador: widget.controlador,
                sesionId: widget.sesionId,
                alCerrar: widget.alCerrar,
              )
            else ...[
              if (_buscandoComando)
                SelectorComandos(
                  comandos: _comandos,
                  consulta: _texto.text,
                  error: _comandosError && _comandos == null,
                  alElegir: _elegirComando,
                ),
              _Caja(
                controlador: _texto,
                alEnviar: () => _enviar(ya: _trabajando),
                alEnCola: _trabajando ? _enviar : null,
                alDictar: widget.api == null || widget.grabadoraDe == null
                    ? null
                    : () => mostrarHojaDictado(
                        context,
                        widget.api!,
                        widget.grabadoraDe!(),
                        // Lo dictado se suma a lo que ya había en la caja; si salió, la caja se vacía.
                        (m) {
                          final ok = chat.enviar(m);
                          if (ok) _texto.clear();
                          return ok;
                        },
                        groq: Groq.global,
                        textoInicial: _texto.text,
                      ),
                alAdjuntar: widget.api == null || widget.selector == null
                    ? null
                    : () => mostrarHojaImagen(
                        context,
                        widget.api!,
                        widget.sesionId,
                        widget.selector!,
                        // El texto que ya había en la caja viaja con las imágenes: si salió, la caja se vacía.
                        (m) {
                          final ok = chat.enviar(m);
                          if (ok) _texto.clear();
                          return ok;
                        },
                        grabadoraDe: widget.grabadoraDe,
                        groq: Groq.global,
                        textoInicial: _texto.text,
                        alEscribir: (t) => _texto.value = TextEditingValue(
                          text: t,
                          selection: TextSelection.collapsed(offset: t.length),
                        ),
                      ),
              ),
            ],
          ],
        ),
      );
    },
  );
}

/// Un mensaje que ya salió y espera que la PC lo confirme: «Enviando…» con ruedita, o «No se confirmó» si no llegó.
class _Enviado extends StatelessWidget {
  const _Enviado({
    required this.enviado,
    required this.alDescartar,
    required this.alReintentar,
    required this.alEditar,
  });

  final Enviado enviado;
  final VoidCallback alDescartar;
  final VoidCallback alReintentar;
  final VoidCallback alEditar;

  @override
  Widget build(BuildContext context) {
    final mal = enviado.sinConfirmar;
    final color = mal ? C.bad : C.accent;
    return Container(
      width: double.infinity,
      margin: const EdgeInsets.fromLTRB(14, 0, 14, 6),
      padding: const EdgeInsets.fromLTRB(12, 6, 2, 6),
      decoration: BoxDecoration(
        color: color.withValues(alpha: 0.10),
        borderRadius: BorderRadius.circular(10),
        border: Border.all(color: color.withValues(alpha: 0.4)),
      ),
      child: Row(
        children: [
          mal
              ? Icon(Icons.error_outline, size: 14, color: color)
              : SizedBox(
                  width: 14,
                  height: 14,
                  child: CircularProgressIndicator(
                    strokeWidth: 2,
                    color: color,
                  ),
                ),
          const SizedBox(width: 8),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  enviado.texto,
                  maxLines: 2,
                  overflow: TextOverflow.ellipsis,
                ),
                Text(
                  mal
                      ? (enviado.motivo?.isNotEmpty == true
                            ? enviado.motivo!
                            : T.sinConfirmar)
                      : (enviado.enCola ? T.enCola : T.enviando),
                  style: TextStyle(color: color, fontSize: 11),
                ),
                if (mal)
                  Row(
                    children: [
                      TextButton.icon(
                        key: const ValueKey('reintentar-enviado'),
                        onPressed: alReintentar,
                        icon: const Icon(Icons.refresh, size: 16),
                        label: const Text(T.reintentar),
                        style: TextButton.styleFrom(
                          minimumSize: const Size(48, 48),
                        ),
                      ),
                      TextButton.icon(
                        key: const ValueKey('editar-enviado'),
                        onPressed: alEditar,
                        icon: const Icon(Icons.edit_outlined, size: 16),
                        label: const Text(T.editar),
                        style: TextButton.styleFrom(
                          minimumSize: const Size(48, 48),
                        ),
                      ),
                    ],
                  ),
              ],
            ),
          ),
          if (mal)
            IconButton(
              tooltip: T.descartar,
              onPressed: alDescartar,
              icon: Icon(Icons.close, size: 18, color: C.mute),
              constraints: const BoxConstraints(minWidth: 48, minHeight: 48),
            ),
        ],
      ),
    );
  }
}

/// Un mensaje escrito sin conexión que todavía no salió. Se puede descartar.
class _Pendiente extends StatelessWidget {
  const _Pendiente({required this.texto, required this.alDescartar});

  final String texto;
  final VoidCallback alDescartar;

  @override
  Widget build(BuildContext context) => Container(
    width: double.infinity,
    margin: const EdgeInsets.fromLTRB(14, 0, 14, 6),
    padding: const EdgeInsets.fromLTRB(12, 4, 2, 4),
    decoration: BoxDecoration(
      color: C.warn.withValues(alpha: 0.10),
      borderRadius: BorderRadius.circular(10),
      border: Border.all(color: C.warn.withValues(alpha: 0.4)),
    ),
    child: Row(
      children: [
        Icon(Icons.schedule, size: 14, color: C.warn),
        const SizedBox(width: 8),
        Expanded(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text(texto, maxLines: 2, overflow: TextOverflow.ellipsis),
              Text(
                T.seEnviaAlReconectar,
                style: TextStyle(color: C.warn, fontSize: 11),
              ),
            ],
          ),
        ),
        IconButton(
          tooltip: T.descartar,
          onPressed: alDescartar,
          icon: Icon(Icons.close, size: 18, color: C.mute),
          constraints: const BoxConstraints(minWidth: 48, minHeight: 48),
        ),
      ],
    ),
  );
}

class _Aviso extends StatelessWidget {
  const _Aviso(this.texto, this.color);

  final String texto;
  final Color color;

  @override
  Widget build(BuildContext context) => Container(
    width: double.infinity,
    color: color.withValues(alpha: 0.14),
    padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 6),
    child: Text(texto, style: TextStyle(color: color, fontSize: 12)),
  );
}

/// Un mensaje del chat. Es público para poder probarlo solo.
class Burbuja extends StatelessWidget {
  const Burbuja(this.m, {super.key});

  final Mensaje m;

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    if (m.rol == 'tool') {
      return Padding(
        padding: const EdgeInsets.symmetric(vertical: 3),
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(
              m.herramienta,
              style: TextStyle(color: C.accent, fontSize: 11),
            ),
            const SizedBox(width: 8),
            Expanded(
              child: Text(
                m.texto,
                maxLines: 2,
                overflow: TextOverflow.ellipsis,
                style: tt.bodySmall?.copyWith(fontFamily: 'monospace'),
              ),
            ),
          ],
        ),
      );
    }
    if (m.rol == 'user') {
      return Align(
        alignment: Alignment.centerRight,
        child: Container(
          margin: const EdgeInsets.symmetric(vertical: 5),
          padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
          constraints: BoxConstraints(
            maxWidth: MediaQuery.of(context).size.width * 0.82,
          ),
          decoration: BoxDecoration(
            color: C.raised,
            borderRadius: BorderRadius.circular(12),
            border: Border.all(color: C.line),
          ),
          child: TextoConEnlaces(m.texto, estilo: tt.bodyMedium),
        ),
      );
    }
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 5),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          // Una sola zona de selección para todo el mensaje: mantener apretado selecciona y ofrece copiar, y se puede
          // arrastrar de un párrafo al siguiente (con `selectable: true` cada párrafo era una selección aparte).
          SelectionArea(
            child: MarkdownBody(
              data: m.texto,
              // Con GitHub-flavored, una dirección suelta («https://…») también se vuelve enlace.
              extensionSet: md.ExtensionSet.gitHubFlavored,
              onTapLink: (_, href, _) => mostrarHojaEnlace(context, href),
              builders: {'pre': _BloqueCodigo()},
              styleSheet: MarkdownStyleSheet(
                p: tt.bodyMedium,
                code: TextStyle(
                  fontFamily: 'monospace',
                  fontSize: 12,
                  backgroundColor: C.raised,
                ),
                codeblockDecoration: BoxDecoration(
                  color: C.raised,
                  borderRadius: BorderRadius.circular(8),
                ),
                a: TextStyle(color: C.accent),
              ),
            ),
          ),
        ],
      ),
    );
  }
}

/// Copia un texto y avisa. Solo se ofrece donde se sabe qué se copia (cada bloque de código); en los párrafos de la
/// conversación un icono suelto copiaba el mensaje entero sin que se viera cuál, así que ahí se copia seleccionando.
class _BotonCopiar extends StatelessWidget {
  const _BotonCopiar({
    required this.texto,
    required this.tooltip,
    required this.aviso,
  });

  final String texto;
  final String tooltip;
  final String aviso;

  @override
  Widget build(BuildContext context) => IconButton(
    tooltip: tooltip,
    iconSize: 16,
    color: C.mute,
    constraints: const BoxConstraints(minWidth: 48, minHeight: 48),
    icon: const Icon(Icons.copy_outlined),
    onPressed: () {
      Clipboard.setData(ClipboardData(text: texto));
      ScaffoldMessenger.of(context)
        ..hideCurrentSnackBar()
        ..showSnackBar(SnackBar(content: Text(aviso)));
    },
  );
}

/// Bloque de código (``` … ```) con su botón de copiar arriba a la derecha: para llevarse de un toque una URL, un
/// comando o una ruta sin tener que seleccionarlos a mano.
class _BloqueCodigo extends MarkdownElementBuilder {
  @override
  Widget? visitElementAfterWithContext(
    BuildContext context,
    md.Element element,
    TextStyle? preferredStyle,
    TextStyle? parentStyle,
  ) {
    final codigo = element.textContent.replaceAll(RegExp(r'\n$'), '');
    return Container(
      width: double.infinity,
      margin: const EdgeInsets.symmetric(vertical: 4),
      decoration: BoxDecoration(
        color: C.raised,
        borderRadius: BorderRadius.circular(8),
      ),
      child: Stack(
        children: [
          SingleChildScrollView(
            scrollDirection: Axis.horizontal,
            padding: const EdgeInsets.fromLTRB(10, 10, 40, 10),
            child: Text(
              codigo,
              style: const TextStyle(fontFamily: 'monospace', fontSize: 12),
            ),
          ),
          Positioned(
            top: 0,
            right: 0,
            child: _BotonCopiar(
              texto: codigo,
              tooltip: T.copiarCodigo,
              aviso: T.codigoCopiado,
            ),
          ),
        ],
      ),
    );
  }
}

class _Caja extends StatelessWidget {
  const _Caja({
    required this.controlador,
    required this.alEnviar,
    this.alEnCola,
    this.alDictar,
    this.alAdjuntar,
  });

  final TextEditingController controlador;
  final VoidCallback alEnviar;

  /// Solo mientras Claude trabaja: el botón de enviar pasa a «enviar ya» (ámbar) y aparece al lado «dejar en cola»,
  /// que lo manda como un mensaje común.
  final VoidCallback? alEnCola;
  final VoidCallback? alDictar;
  final VoidCallback? alAdjuntar;

  @override
  Widget build(BuildContext context) => Container(
    decoration: BoxDecoration(
      color: C.surface,
      border: Border(top: BorderSide(color: C.line)),
    ),
    padding: const EdgeInsets.fromLTRB(10, 8, 6, 8),
    child: Row(
      crossAxisAlignment: CrossAxisAlignment.end,
      children: [
        if (alAdjuntar != null)
          IconButton(
            tooltip: T.adjuntar,
            onPressed: alAdjuntar,
            icon: Icon(Icons.attach_file, color: C.mute),
            constraints: const BoxConstraints(minWidth: 48, minHeight: 48),
          ),
        Expanded(
          child: TextField(
            controller: controlador,
            minLines: 1,
            maxLines: 5,
            keyboardType: TextInputType.multiline,
            textCapitalization: TextCapitalization.sentences,
            decoration: InputDecoration(
              hintText: T.escribiAlgo,
              isDense: true,
              filled: true,
              fillColor: C.raised,
              contentPadding: const EdgeInsets.symmetric(
                horizontal: 12,
                vertical: 11,
              ),
              border: OutlineInputBorder(
                borderRadius: BorderRadius.circular(18),
                borderSide: BorderSide.none,
              ),
            ),
          ),
        ),
        if (alDictar != null)
          IconButton(
            tooltip: T.dictar,
            onPressed: alDictar,
            icon: Icon(Icons.mic_none, color: C.mute),
            constraints: const BoxConstraints(minWidth: 48, minHeight: 48),
          ),
        // Sin botón de parar junto a «Enviar»: quedaba pegado y se tocaba sin querer. Interrumpir está en el menú ⋮.
        // Mientras Claude trabaja hay dos formas de mandar y las dos se ven: «Dejar en cola» (lo lee al terminar el paso)
        // y «Enviar ya». Antes la cola se alcanzaba solo con una pulsación larga y nadie la descubría.
        if (alEnCola != null)
          IconButton(
            key: const Key('enviar-cola'),
            tooltip: T.dejarEnCola,
            onPressed: alEnCola,
            icon: Icon(Icons.schedule_send_outlined, color: C.accent),
            constraints: const BoxConstraints(minWidth: 48, minHeight: 48),
          ),
        IconButton(
          key: const Key('enviar'),
          tooltip: alEnCola == null ? T.enviar : T.enviarYa,
          onPressed: alEnviar,
          icon: Icon(
            alEnCola == null ? Icons.arrow_upward : Icons.bolt,
            color: alEnCola == null ? C.accent : C.warn,
          ),
          constraints: const BoxConstraints(minWidth: 48, minHeight: 48),
        ),
      ],
    ),
  );
}

/// La sesión no tiene proceso (por ejemplo, tras reiniciar el servicio). Escribirle no llegaría a ningún lado, así que
/// en lugar de la caja de texto se ofrece reabrirla —retoma la conversación— o cerrarla.
class _Detenida extends StatefulWidget {
  const _Detenida({
    required this.controlador,
    required this.sesionId,
    this.alCerrar,
  });

  final Controlador controlador;
  final String sesionId;
  final VoidCallback? alCerrar;

  @override
  State<_Detenida> createState() => _DetenidaState();
}

class _DetenidaState extends State<_Detenida> {
  bool _ocupada = false;

  Future<void> _hacer(
    Future<void> Function() accion, {
    bool cierra = false,
  }) async {
    final mensajes = ScaffoldMessenger.of(context);
    setState(() => _ocupada = true);
    try {
      await accion();
      if (cierra) widget.alCerrar?.call();
    } catch (_) {
      mensajes.showSnackBar(const SnackBar(content: Text(T.noSePudo)));
    } finally {
      if (mounted) setState(() => _ocupada = false);
    }
  }

  /// Cerrar una sesión detenida con worktree también pregunta si se borra el worktree.
  Future<void> _cerrar() async {
    final sesion = widget.controlador.sesionPorId(widget.sesionId);
    final wt = sesion == null
        ? (borrar: false, forzar: false)
        : await preguntarWorktree(context, widget.controlador, sesion);
    if (wt == null || !mounted) return;
    final mensajes = ScaffoldMessenger.of(context);
    String? quedo;
    await _hacer(() async {
      quedo = await widget.controlador.cerrar(
        widget.sesionId,
        borrarWorktree: wt.borrar,
        forzar: wt.forzar,
      );
    }, cierra: true);
    if (quedo != null) {
      mensajes.showSnackBar(SnackBar(content: Text(T.worktreeQuedo(quedo!))));
    }
  }

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    return Container(
      width: double.infinity,
      decoration: BoxDecoration(
        color: C.surface,
        border: Border(top: BorderSide(color: C.line)),
      ),
      padding: const EdgeInsets.fromLTRB(14, 12, 14, 12),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text(T.sesionDetenida, style: tt.titleMedium),
          const SizedBox(height: 4),
          Text(T.sesionDetenidaDetalle, style: tt.bodySmall),
          const SizedBox(height: 10),
          Row(
            children: [
              Expanded(
                child: OutlinedButton(
                  onPressed: _ocupada ? null : _cerrar,
                  child: const Text(T.cerrar),
                ),
              ),
              const SizedBox(width: 10),
              Expanded(
                child: FilledButton(
                  onPressed: _ocupada
                      ? null
                      : () => _hacer(
                          () => widget.controlador.reiniciar(widget.sesionId),
                        ),
                  child: const Text(T.reabrir),
                ),
              ),
            ],
          ),
        ],
      ),
    );
  }
}

/// Dentro del chat: Claude está esperando una decisión o una respuesta de esta sesión. «Ver» abre la misma hoja que
/// Atención, así se resuelve sin salir de la conversación.
class _AvisoPedido extends StatelessWidget {
  const _AvisoPedido({required this.controlador, required this.permiso});

  final Controlador controlador;
  final Permiso permiso;

  @override
  Widget build(BuildContext context) => Container(
    width: double.infinity,
    color: C.warn.withValues(alpha: 0.14),
    padding: const EdgeInsets.fromLTRB(14, 4, 6, 4),
    child: Row(
      children: [
        Expanded(
          child: Text(
            permiso.esPregunta ? T.claudePregunta : T.claudeEspera,
            style: TextStyle(color: C.warn, fontSize: 12),
          ),
        ),
        TextButton(
          onPressed: () => mostrarHojaPermiso(context, controlador, permiso),
          child: const Text(T.verPedido),
        ),
      ],
    ),
  );
}
