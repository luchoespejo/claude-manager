import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import '../api.dart';
import '../controlador.dart';
import '../enlaces.dart';
import '../escala_texto.dart';
import '../groq.dart';
import '../idioma.dart';
import 'baul.dart';
import 'conexion.dart';
import '../preferencias.dart';
import '../registro.dart';
import '../seguridad.dart';
import '../textos.dart';
import '../theme.dart';
import '../version.dart';
import '../widgets.dart';
import 'prs_repos.dart';

/// Ajustes: qué avisos llegan, la protección con huella, la conexión con la PC y desvincular el celular.
class Ajustes extends StatefulWidget {
  const Ajustes({
    super.key,
    required this.controlador,
    required this.alDesvincular,
    required this.seguridad,
    this.alCambiarHost,
    this.escanear,
  });

  final Controlador controlador;
  final VoidCallback alDesvincular;

  /// Se llama después de elegir o agregar otra PC, con la nueva ya activa en la `Api`.
  final VoidCallback? alCambiarHost;

  /// Permite que las pruebas escaneen sin cámara.
  final Future<String?> Function(BuildContext)? escanear;
  final Seguridad seguridad;

  @override
  State<Ajustes> createState() => _AjustesState();
}

class _AjustesState extends State<Ajustes> {
  Controlador get controlador => widget.controlador;
  Preferencias get _pref => widget.seguridad.preferencias;

  /// Guarda lo que cambió y redibuja. El servicio de avisos lo lee de nuevo antes de cada decisión.
  Future<void> _cambiar(void Function() cambio) async {
    setState(cambio);
    await _pref.guardar();
  }

  /// Activar la huella exige que el celular tenga una y que funcione ahora: si no, quedaría una protección que bloquea
  /// aprobar permisos sin forma de pasarla.
  Future<void> _conHuella(bool quiere, void Function(bool) poner) async {
    if (quiere) {
      final mensajes = ScaffoldMessenger.of(context);
      if (!await widget.seguridad.huella.disponible()) {
        mensajes.showSnackBar(SnackBar(content: Text(T.huellaNoDisponible)));
        return;
      }
      if (!await widget.seguridad.huella.pedir(T.confirmaHuella)) return;
    }
    await _cambiar(() => poner(quiere));
  }

  Future<void> _desvincular(BuildContext context) async {
    final nav = Navigator.of(context);
    final ok = await confirmarAccion(
      context,
      titulo: T.confirmarDesvincular,
      detalle: T.confirmarDesvincularDetalle,
      accion: T.desvincular,
    );
    if (!ok) return;
    await controlador.api.desvincular();
    nav.pop();
    widget.alDesvincular();
  }

  Future<void> _cambiarA(Host h) async {
    final nav = Navigator.of(context);
    await controlador.api.cambiarA(h);
    nav.pop();
    widget.alCambiarHost?.call();
  }

  /// Vincula otra PC con la pantalla de conexión de siempre. Al terminar queda como la activa: se cierran las dos
  /// pantallas (esta y la de conexión) y la app rehace todo con la nueva.
  void _agregar() {
    final nav = Navigator.of(context);
    nav.push(
      MaterialPageRoute<void>(
        builder: (_) => Scaffold(
          appBar: AppBar(title: Text(T.agregarPc)),
          body: SafeArea(
            child: Conexion(
              api: controlador.api,
              escanear: widget.escanear,
              alVincular: () {
                nav.popUntil((r) => r.isFirst);
                widget.alCambiarHost?.call();
              },
            ),
          ),
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    return Scaffold(
      body: SafeArea(
        child: ListenableBuilder(
          listenable: controlador,
          builder: (context, _) => ListView(
            padding: const EdgeInsets.only(bottom: 16),
            children: [
              Padding(
                padding: const EdgeInsets.fromLTRB(4, 6, 14, 4),
                child: Row(
                  children: [
                    IconButton(
                      tooltip: T.volver,
                      onPressed: () => Navigator.of(context).maybePop(),
                      icon: const Icon(Icons.arrow_back),
                      constraints: const BoxConstraints(
                        minWidth: 44,
                        minHeight: 44,
                      ),
                    ),
                    Text(T.ajustes, style: tt.titleLarge),
                  ],
                ),
              ),
              if (controlador.versionNueva case final v?)
                ListTile(
                  key: const Key('version-nueva'),
                  leading: Icon(
                    Icons.system_update_outlined,
                    color: C.accent,
                    size: 20,
                  ),
                  title: Text(T.versionNueva(v)),
                  subtitle: Text(
                    T.versionNuevaDetalle(controlador.version),
                    style: tt.bodySmall,
                  ),
                  onTap: () => abrirEnNavegador(Uri.parse(paginaDescargas)),
                ),
              _Seccion(T.apariencia),
              const _TamanoLetra(),
              const _SelectorTema(),
              const _SelectorIdioma(),
              _Seccion(T.avisosTitulo),
              _Interruptor(
                titulo: T.avisoPermisosAjuste,
                detalle: T.avisoPermisosDetalle,
                valor: _pref.permisos,
                alCambiar: (v) => _cambiar(() => _pref.permisos = v),
              ),
              _Interruptor(
                titulo: T.avisoTerminoAjuste,
                valor: _pref.sesionTermino,
                alCambiar: (v) => _cambiar(() => _pref.sesionTermino = v),
              ),
              _Interruptor(
                titulo: T.avisoNoMolestar,
                detalle: T.avisoNoMolestarDetalle,
                valor: _pref.noMolestar,
                alCambiar: (v) => _cambiar(() => _pref.noMolestar = v),
              ),
              ListTile(
                key: const Key('abrir-baul'),
                leading: const Icon(Icons.inventory_2_outlined, size: 20),
                title: Text(T.baulEntrada),
                subtitle: Text(T.baulEntradaDetalle, style: tt.bodySmall),
                trailing: const Icon(Icons.chevron_right),
                onTap: () => Navigator.of(context).push(
                  MaterialPageRoute<void>(
                    builder: (_) => PantallaBaul(
                      api: controlador.api,
                      cuentas: controlador.cuentas,
                    ),
                  ),
                ),
              ),
              ListTile(
                key: const Key('abrir-prs-repos'),
                leading: const Icon(Icons.merge_type, size: 20),
                title: Text(T.prsReposEntrada),
                subtitle: Text(T.prsReposEntradaDetalle, style: tt.bodySmall),
                trailing: const Icon(Icons.chevron_right),
                onTap: () => Navigator.of(context).push(
                  MaterialPageRoute<void>(
                    builder: (_) => const ElegirReposPr(),
                  ),
                ),
              ),
              _Seccion(T.dictadoTitulo),
              const _CampoGroq(),
              _Seccion(T.seguridad),
              _Interruptor(
                titulo: T.huellaPermisos,
                detalle: T.huellaPermisosDetalle,
                valor: _pref.huellaPermisos,
                alCambiar: (v) =>
                    _conHuella(v, (x) => _pref.huellaPermisos = x),
              ),
              _Interruptor(
                titulo: T.bloquearAlAbrir,
                valor: _pref.bloquearAlAbrir,
                alCambiar: (v) =>
                    _conHuella(v, (x) => _pref.bloquearAlAbrir = x),
              ),
              if (controlador.api.errorAlGuardar != null) ...[
                _Seccion(T.diagnostico),
                Padding(
                  padding: const EdgeInsets.symmetric(horizontal: 16),
                  child: SelectableText(
                    controlador.api.errorAlGuardar!,
                    style: TextStyle(
                      fontFamily: 'monospace',
                      fontSize: 11,
                      color: C.warn,
                    ),
                  ),
                ),
              ],
              _Seccion(T.conexion),
              for (final h in controlador.api.conActiva)
                if (h.base == controlador.api.base)
                  ListTile(
                    key: Key('host-${h.nombre}'),
                    title: Text(
                      Uri.parse(h.base).authority,
                      style: const TextStyle(
                        fontFamily: 'monospace',
                        fontSize: 13,
                      ),
                    ),
                    subtitle: Text(
                      controlador.conectada
                          ? T.conectadaPorTailscale
                          : T.sinConexionTailscale,
                      style: tt.bodySmall,
                    ),
                    trailing: Icon(
                      Icons.circle,
                      size: 9,
                      color: controlador.conectada ? C.ok : C.bad,
                    ),
                  )
                else
                  ListTile(
                    key: Key('host-${h.nombre}'),
                    title: Text(
                      Uri.parse(h.base).authority,
                      style: const TextStyle(
                        fontFamily: 'monospace',
                        fontSize: 13,
                      ),
                    ),
                    subtitle: Text(T.tocaParaCambiar, style: tt.bodySmall),
                    trailing: Icon(Icons.swap_horiz, size: 18, color: C.mute),
                    onTap: () => _cambiarA(h),
                  ),
              ListTile(
                key: const Key('agregar-pc'),
                leading: Icon(Icons.add, color: C.accent, size: 20),
                title: Text(T.agregarPc),
                subtitle: Text(T.agregarPcDetalle, style: tt.bodySmall),
                onTap: _agregar,
              ),
              ListTile(
                leading: Icon(Icons.link_off, color: C.bad, size: 20),
                title: Text(T.desvincular, style: TextStyle(color: C.bad)),
                subtitle: Text(T.desvincularDetalle, style: tt.bodySmall),
                onTap: () => _desvincular(context),
              ),
              _Seccion(T.registro),
              const _VistaRegistro(),
              const SizedBox(height: 16),
              Center(child: Text(T.version, style: tt.bodySmall)),
            ],
          ),
        ),
      ),
    );
  }
}

/// Una barra con cuatro posiciones. Cambia en vivo: el ejemplo de abajo y el chat se reescalan al mover.
class _TamanoLetra extends StatelessWidget {
  const _TamanoLetra();

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    return ValueListenableBuilder<double>(
      valueListenable: EscalaTexto.global,
      builder: (context, actual, _) {
        final i = EscalaTexto.pasos.indexWhere((x) => x.$1 == actual);
        final nombre = EscalaTexto.pasos[i < 0 ? 1 : i].$2;
        return Padding(
          padding: const EdgeInsets.fromLTRB(16, 8, 16, 8),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Row(
                children: [
                  Expanded(child: Text(T.tamanoLetra, style: tt.bodyLarge)),
                  Text(nombre, style: tt.bodySmall),
                ],
              ),
              const SizedBox(height: 4),
              Text(T.tamanoLetraDetalle, style: tt.bodySmall),
              Slider(
                key: const Key('escala-barra'),
                min: 0,
                max: (EscalaTexto.pasos.length - 1).toDouble(),
                divisions: EscalaTexto.pasos.length - 1,
                value: (i < 0 ? 1 : i).toDouble(),
                label: nombre,
                onChanged: (v) =>
                    EscalaTexto.global.elegir(EscalaTexto.pasos[v.round()].$1),
              ),
              EscalaTexto.aplicar(
                hijo: (c) => Text(
                  T.tamanoLetraEjemplo,
                  style: Theme.of(c).textTheme.bodyMedium,
                ),
              ),
            ],
          ),
        );
      },
    );
  }
}

class _Seccion extends StatelessWidget {
  const _Seccion(this.texto);

  final String texto;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.fromLTRB(16, 16, 16, 4),
    child: Text(
      texto.toUpperCase(),
      style: TextStyle(color: C.mute, fontSize: 11, letterSpacing: 0.6),
    ),
  );
}

class _Interruptor extends StatelessWidget {
  const _Interruptor({
    required this.titulo,
    this.detalle,
    required this.valor,
    required this.alCambiar,
  });

  final String titulo;
  final String? detalle;
  final bool valor;
  final void Function(bool) alCambiar;

  @override
  Widget build(BuildContext context) => SwitchListTile(
    title: Text(titulo),
    subtitle: detalle == null
        ? null
        : Text(detalle!, style: Theme.of(context).textTheme.bodySmall),
    value: valor,
    onChanged: alCambiar,
  );
}

/// Lo que pasó en la app (vínculo, guardado, conexión), con «Copiar» para pegarlo en un mensaje cuando algo falla.
class _VistaRegistro extends StatelessWidget {
  const _VistaRegistro();

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: Registro.instancia,
    builder: (context, _) {
      final r = Registro.instancia;
      final ultimas = r.lineas.reversed.take(200).toList().reversed.join('\n');
      return Padding(
        padding: const EdgeInsets.symmetric(horizontal: 16),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            // Alto fijo con scroll propio: el registro crece sin límite y empujaba todo lo de abajo. `reverse` deja
            // pegado al final, que es lo más nuevo.
            Container(
              constraints: const BoxConstraints(maxHeight: 220),
              width: double.infinity,
              padding: const EdgeInsets.all(10),
              decoration: BoxDecoration(
                color: C.surface,
                border: Border.all(color: C.line),
                borderRadius: BorderRadius.circular(10),
              ),
              child: SingleChildScrollView(
                reverse: true,
                child: SelectableText(
                  ultimas.isEmpty ? T.registroVacio : ultimas,
                  style: TextStyle(
                    fontFamily: 'monospace',
                    fontSize: 11,
                    color: C.mute,
                  ),
                ),
              ),
            ),
            const SizedBox(height: 8),
            Row(
              children: [
                OutlinedButton(
                  onPressed: r.lineas.isEmpty
                      ? null
                      : () async {
                          final mensajes = ScaffoldMessenger.of(context);
                          await Clipboard.setData(ClipboardData(text: r.texto));
                          mensajes.showSnackBar(
                            SnackBar(content: Text(T.registroCopiado)),
                          );
                        },
                  child: Text(T.copiar),
                ),
                const SizedBox(width: 8),
                TextButton(
                  onPressed: r.lineas.isEmpty
                      ? null
                      : () async {
                          if (await confirmarAccion(
                            context,
                            titulo: T.confirmarBorrarRegistro,
                            detalle: T.confirmarBorrarRegistroDetalle,
                            accion: T.borrarRegistro,
                          )) {
                            r.borrar();
                          }
                        },
                  child: Text(T.borrarRegistro, style: TextStyle(color: C.bad)),
                ),
              ],
            ),
          ],
        ),
      );
    },
  );
}

/// Dictado con Groq. Tiene dos estados claros: sin clave (se pega una) y conectado (estado, interruptor y cupo). La clave se
/// pega una vez, queda cifrada y nunca se vuelve a mostrar; antes de guardarla se verifica contra Groq.
class _CampoGroq extends StatefulWidget {
  const _CampoGroq();

  @override
  State<_CampoGroq> createState() => _CampoGroqState();
}

class _CampoGroqState extends State<_CampoGroq> {
  final _c = TextEditingController();
  bool? _hay;
  bool _editando = false;
  bool _trabajando = false;
  String? _mensaje;

  Groq get _g => Groq.global;

  @override
  void initState() {
    super.initState();
    _g.addListener(_cambio);
    _g.configurada.then((v) {
      if (mounted) setState(() => _hay = v);
    });
  }

  void _cambio() {
    if (mounted) setState(() {});
  }

  @override
  void dispose() {
    _g.removeListener(_cambio);
    _c.dispose();
    super.dispose();
  }

  Future<void> _guardar() async {
    final clave = _c.text.trim();
    if (clave.isEmpty) return;
    setState(() {
      _trabajando = true;
      _mensaje = null;
    });
    await _g.guardarClave(clave);
    final fallo = await _g.verificar();
    final rechazada = fallo == Groq.claveRechazada;
    if (rechazada) await _g.quitarClave();
    if (!mounted) return;
    setState(() {
      _trabajando = false;
      _c.clear();
      _hay = !rechazada;
      _editando = rechazada && _hay == true;
      _mensaje = fallo == null
          ? T.claveGuardadaOk
          : rechazada
          ? T.claveRechazada
          : T.claveGuardadaSinVerificar(fallo);
    });
  }

  Future<void> _quitar() async {
    await _g.quitarClave();
    if (!mounted) return;
    setState(() {
      _hay = false;
      _editando = false;
      _mensaje = T.claveQuitada;
    });
  }

  String _hace(DateTime t) {
    final d = DateTime.now().difference(t);
    if (d.inMinutes < 1) return tr('hace un momento', 'just now');
    if (d.inMinutes < 60) {
      return tr('hace ${d.inMinutes} min', '${d.inMinutes} min ago');
    }
    if (d.inHours < 24) return tr('hace ${d.inHours} h', '${d.inHours} h ago');
    return tr('hace ${d.inDays} d', '${d.inDays} d ago');
  }

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    final hay = _hay == true;
    final activa = _g.activa;
    final color = !hay ? C.mute : (activa ? C.ok : C.warn);
    final titulo = !hay
        ? T.groqSinClave
        : (activa ? T.groqConectado : T.groqConectadoApagado);
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: 16),
      // Material y no Container con fondo: el interruptor es un ListTile y su efecto al tocar se pinta sobre el Material.
      child: Material(
        color: C.raised,
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(12),
          side: BorderSide(color: color.withValues(alpha: 0.35)),
        ),
        child: Padding(
          padding: const EdgeInsets.fromLTRB(14, 12, 14, 12),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Row(
                children: [
                  Icon(Icons.circle, size: 10, color: color),
                  const SizedBox(width: 8),
                  Expanded(
                    child: Text(
                      titulo,
                      style: tt.titleSmall?.copyWith(
                        fontWeight: FontWeight.w600,
                      ),
                    ),
                  ),
                ],
              ),
              if (hay) ...[
                SwitchListTile(
                  key: const Key('groq-activa'),
                  contentPadding: EdgeInsets.zero,
                  dense: true,
                  title: Text(T.groqDictarCon),
                  subtitle: Text(
                    activa ? T.groqDictarConOn : T.groqDictarConOff,
                    style: tt.bodySmall,
                  ),
                  value: activa,
                  onChanged: _g.cambiarActiva,
                ),
                _Cupo(cupo: _g.cupo, hace: _hace),
              ],
              if (!hay || _editando) ...[
                const SizedBox(height: 8),
                TextField(
                  key: const Key('campo-groq'),
                  controller: _c,
                  obscureText: true,
                  enableSuggestions: false,
                  autocorrect: false,
                  decoration: InputDecoration(
                    labelText: T.groqClaveEtiqueta,
                    helperText: T.groqClaveAyuda,
                  ),
                ),
                const SizedBox(height: 8),
                Row(
                  children: [
                    FilledButton(
                      key: const Key('guardar-groq'),
                      onPressed: _trabajando ? null : _guardar,
                      child: Text(T.guardarYProbar),
                    ),
                    if (_editando) ...[
                      const SizedBox(width: 8),
                      TextButton(
                        onPressed: () => setState(() {
                          _editando = false;
                          _c.clear();
                        }),
                        child: Text(T.groqCancelar),
                      ),
                    ],
                  ],
                ),
              ] else
                Row(
                  children: [
                    TextButton(
                      key: const Key('groq-cambiar'),
                      onPressed: () => setState(() => _editando = true),
                      child: Text(T.groqCambiarClave),
                    ),
                    TextButton(
                      onPressed: _quitar,
                      child: Text(
                        T.quitarClave,
                        style: TextStyle(color: C.bad),
                      ),
                    ),
                  ],
                ),
              if (_mensaje != null) ...[
                const SizedBox(height: 6),
                Text(_mensaje!, style: tt.bodySmall),
              ],
            ],
          ),
        ),
      ),
    );
  }
}

/// Cuánto le queda a la cuenta de Groq hoy: la barra baja a medida que se usa. Sin dato todavía, dice cuándo aparece.
class _Cupo extends StatelessWidget {
  const _Cupo({required this.cupo, required this.hace});

  final CupoGroq? cupo;
  final String Function(DateTime) hace;

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    final c = cupo;
    if (c == null) {
      return Text(T.groqCupoSinDato, style: tt.bodySmall);
    }
    final bajo = c.fraccion < 0.15;
    return Column(
      key: const Key('groq-cupo'),
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Row(
          children: [
            Expanded(child: Text(T.groqCupoTitulo, style: tt.bodySmall)),
            Text(
              T.groqCupo(c.restantes, c.limite),
              style: tt.bodySmall?.copyWith(
                color: bajo ? C.warn : C.fg,
                fontWeight: FontWeight.w600,
              ),
            ),
          ],
        ),
        const SizedBox(height: 4),
        ClipRRect(
          borderRadius: BorderRadius.circular(3),
          child: LinearProgressIndicator(
            value: c.fraccion,
            minHeight: 5,
            color: bajo ? C.warn : C.ok,
            backgroundColor: C.line,
          ),
        ),
        const SizedBox(height: 2),
        Text(
          tr('Dato de ${hace(c.cuando)}', 'Data from ${hace(c.cuando)}'),
          style: tt.bodySmall,
        ),
        const SizedBox(height: 4),
        Text(T.groqCupoRepone, style: tt.bodySmall),
      ],
    );
  }
}

/// Elige la apariencia: «Sistema» sigue el modo claro/oscuro del teléfono; el resto fija una paleta. Cada opción muestra
/// sus colores para elegir sin adivinar.
class _SelectorTema extends StatelessWidget {
  const _SelectorTema();

  @override
  Widget build(BuildContext context) => ValueListenableBuilder<String>(
    valueListenable: TemaApp.elegido,
    builder: (context, elegido, _) => Padding(
      padding: const EdgeInsets.fromLTRB(16, 12, 16, 4),
      child: Wrap(
        spacing: 8,
        runSpacing: 8,
        children: [
          _OpcionTema(
            id: 'sistema',
            nombre: tr('Sistema', 'System'),
            activa: elegido == 'sistema',
          ),
          for (final p in paletas)
            _OpcionTema(
              id: p.id,
              nombre: p.rotulo,
              paleta: p,
              activa: elegido == p.id,
            ),
        ],
      ),
    ),
  );
}

/// El idioma de la app. Es una lista desplegable y no pastillas como el tema: acá no hay nada que comparar a la vista.
class _SelectorIdioma extends StatelessWidget {
  const _SelectorIdioma();

  @override
  Widget build(BuildContext context) => ValueListenableBuilder<String>(
    valueListenable: Idioma.elegido,
    builder: (context, elegido, _) => ListTile(
      title: Text(T.idioma, style: Theme.of(context).textTheme.bodyLarge),
      trailing: DropdownButton<String>(
        key: const Key('elegir-idioma'),
        value: elegido,
        underline: const SizedBox.shrink(),
        items: [
          DropdownMenuItem(
            value: Idioma.sistema,
            child: Text(T.idiomaTelefono),
          ),
          // Cada idioma con su propio nombre: quien no entiende el actual tiene que poder encontrar el suyo.
          const DropdownMenuItem(value: 'es', child: Text('Español')),
          const DropdownMenuItem(value: 'en', child: Text('English')),
        ],
        onChanged: (v) => Idioma.elegir(v ?? Idioma.sistema),
      ),
    ),
  );
}

class _OpcionTema extends StatelessWidget {
  const _OpcionTema({
    required this.id,
    required this.nombre,
    this.paleta,
    required this.activa,
  });

  final String id;
  final String nombre;
  final Paleta? paleta;
  final bool activa;

  @override
  Widget build(BuildContext context) => Semantics(
    button: true,
    selected: activa,
    label: tr('Tema $nombre', '$nombre theme'),
    child: InkWell(
      borderRadius: BorderRadius.circular(22),
      onTap: () => TemaApp.elegir(id),
      child: Container(
        constraints: const BoxConstraints(minHeight: 44),
        padding: const EdgeInsets.symmetric(horizontal: 12),
        decoration: BoxDecoration(
          color: activa ? C.raised : Colors.transparent,
          border: Border.all(
            color: activa ? C.accent : C.line,
            width: activa ? 1.5 : 1,
          ),
          borderRadius: BorderRadius.circular(22),
        ),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            if (paleta != null) ...[
              Container(
                width: 18,
                height: 18,
                decoration: BoxDecoration(
                  color: paleta!.bg,
                  shape: BoxShape.circle,
                  border: Border.all(color: paleta!.accent, width: 4),
                ),
              ),
              const SizedBox(width: 8),
            ] else ...[
              Icon(Icons.brightness_auto, size: 18, color: C.mute),
              const SizedBox(width: 8),
            ],
            Text(nombre, style: TextStyle(color: C.fg, fontSize: 13)),
          ],
        ),
      ),
    ),
  );
}
