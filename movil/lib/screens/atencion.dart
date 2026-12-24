import 'package:flutter/material.dart';

import '../controlador.dart';
import '../modelos.dart';
import '../modelos_orq.dart';
import '../textos.dart';
import 'hoja_permiso.dart';
import '../theme.dart';
import '../widgets.dart';
import 'codigo.dart' show iconoEstado;
import 'tarjetas.dart' show DetalleJira, hojaTarjeta;

/// Cuánto atrás cuenta un movimiento para seguir en «En curso».
const ventanaReciente = Duration(hours: 6);

/// Pestaña Atención: lo que necesita a la persona ahora. Permisos que se resuelven con un toque, sesiones que
/// esperan una respuesta, sesiones de código trabajando y orquestadores: uno que espera algo de la persona va con lo que
/// necesita atención, y uno que trabaja, en curso. Tocar un orquestador abre su pantalla, no su chat.
class Atencion extends StatelessWidget {
  const Atencion({
    super.key,
    required this.controlador,
    this.alAbrir,
    this.alAbrirOrq,
    this.alAjustes,
  });

  final Controlador controlador;

  /// Se llama al tocar un orquestador.
  final void Function(Orq)? alAbrirOrq;

  /// Se llama al tocar una sesión (no un permiso: esos se resuelven con ✓ y ✗).
  final void Function(Sesion)? alAbrir;

  /// Abre Ajustes (desde acá se puede desvincular y ver el registro cuando la conexión falla).
  final VoidCallback? alAjustes;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: controlador,
    builder: (context, _) {
      final c = controlador;
      final sesiones = (c.estado?.sesiones ?? const <Sesion>[]).where(
        (s) => !s.esOrquestador && s.tipo == 'claude',
      );
      final conPermiso = {for (final p in c.permisos) p.sesion};
      final esperan = [
        for (final s in sesiones)
          if (s.estado == 'attention' && !conPermiso.contains(s.id)) s,
      ];
      final trabajando = [
        for (final s in sesiones)
          if (s.estado == 'working' && !conPermiso.contains(s.id)) s,
      ];
      // Las que se usaron hace poco pero ahora están quietas: no necesitan nada, pero son «las de hoy». Las dormidas
      // (sin movimiento en la ventana, o sin ninguno desde que arrancó la PC) quedan solo en Código.
      final ahora = DateTime.now();
      final recientes = [
        for (final s in sesiones)
          if (s.viva &&
              s.estado != 'working' &&
              s.estado != 'attention' &&
              !conPermiso.contains(s.id) &&
              s.movimiento != null &&
              ahora.difference(s.movimiento!) <= ventanaReciente)
            s,
      ]..sort((a, b) => b.movimiento!.compareTo(a.movimiento!));
      // Un orquestador vivo necesita a la persona si un worker pide permiso, si hay un run para revisar o si su propia
      // sesión le hizo una pregunta; si no, y trabaja, va en curso.
      final orqs = c.orquestadores.where((o) => o.viva).toList();
      bool preguntaEnChat(Orq o) => c.sesionPorId(o.id)?.estado == 'attention';
      final orqAtencion = [
        for (final o in orqs)
          if (o.esperaOk || queSigue(o).urgente || preguntaEnChat(o)) o,
      ];
      final orqEnCurso = [
        for (final o in orqs)
          if (!orqAtencion.contains(o) && o.trabajando) o,
      ];
      final hayAtencion =
          c.permisos.isNotEmpty || esperan.isNotEmpty || orqAtencion.isNotEmpty;
      final hayEnCurso =
          trabajando.isNotEmpty ||
          recientes.isNotEmpty ||
          orqEnCurso.isNotEmpty;
      final nuevosJira = c.avisosJira.where((a) => !a.visto).toList();
      final vacio = !hayAtencion && !hayEnCurso && nuevosJira.isEmpty;

      return Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          _Cabecera(
            conectada: c.conectada,
            actualizando: c.actualizando,
            alAjustes: alAjustes,
            hayVersion: c.versionNueva != null,
          ),
          _TotalAgentes(sesiones: c.estado?.sesiones ?? const []),
          Expanded(
            child: vacio
                ? (c.error != null && !c.conectada
                      ? VistaError(
                          mensaje: T.sinConexionDetalle,
                          alReintentar: c.refrescar,
                        )
                      : _Vacio(cargando: c.estado == null && c.error == null))
                : RefreshIndicator(
                    onRefresh: c.refrescar,
                    child: ListView(
                      physics: const AlwaysScrollableScrollPhysics(),
                      padding: const EdgeInsets.only(bottom: 16),
                      children: [
                        if (nuevosJira.isNotEmpty) ...[
                          _Bloque(T.novedadesJira, nuevosJira.length, C.accent),
                          for (final a in nuevosJira.take(8))
                            ListTile(
                              dense: true,
                              title: Text(a.texto),
                              subtitle: Text(
                                '${a.cuenta} · ${a.titulo}',
                                maxLines: 1,
                                overflow: TextOverflow.ellipsis,
                              ),
                              // Se abre el contenido de la tarjeta (lo trae la PC); el enlace a Jira queda como botón de la hoja.
                              onTap: () => hojaTarjeta(
                                context,
                                TarjetaJira(
                                  clave: a.clave,
                                  titulo: a.titulo,
                                  estado: a.tipo == 'status' ? a.hasta : '',
                                  categoria: 'todo',
                                  prioridad: '',
                                  tipo: '',
                                  proyecto: '',
                                  url: a.url,
                                ),
                                cargar: a.cuentaId.isEmpty
                                    ? null
                                    : () async => DetalleJira.desde(
                                        await c.api.obtener(
                                          '/api/m/jira/issue?account=${Uri.encodeQueryComponent(a.cuentaId)}&key=${Uri.encodeQueryComponent(a.clave)}',
                                        ) as Map<String, dynamic>,
                                      ),
                              ),
                            ),
                          Align(
                            alignment: Alignment.centerRight,
                            child: TextButton(
                              onPressed: c.marcarJiraVistos,
                              child: Text(T.marcarVistas),
                            ),
                          ),
                        ],
                        if (hayAtencion) ...[
                          _Bloque(
                            T.necesitanAtencion,
                            c.permisos.length +
                                esperan.length +
                                orqAtencion.length,
                            C.warn,
                          ),
                          for (final o in orqAtencion)
                            _FilaOrq(
                              orq: o,
                              sigue:
                                  preguntaEnChat(o) &&
                                      !o.esperaOk &&
                                      !queSigue(o).urgente
                                  ? QueSigue(
                                      T.orqPreguntaTitulo,
                                      T.orqPreguntaDetalle,
                                      urgente: true,
                                    )
                                  : queSigue(o),
                              color: C.warn,
                              alTocar: alAbrirOrq,
                            ),
                          for (final p in c.permisos)
                            _FilaPermiso(controlador: c, permiso: p),
                          for (final s in esperan)
                            _FilaSesion(
                              controlador: c,
                              sesion: s,
                              color: C.warn,
                              alTocar: alAbrir,
                            ),
                        ],
                        if (hayEnCurso) ...[
                          _Bloque(
                            T.enCurso,
                            trabajando.length +
                                recientes.length +
                                orqEnCurso.length,
                            C.ok,
                            ayuda: T.enCursoAyuda,
                          ),
                          for (final o in orqEnCurso)
                            _FilaOrq(
                              orq: o,
                              sigue: queSigue(o),
                              color: C.ok,
                              alTocar: alAbrirOrq,
                            ),
                          for (final s in trabajando)
                            _FilaSesion(
                              controlador: c,
                              sesion: s,
                              color: C.ok,
                              alTocar: alAbrir,
                            ),
                          for (final s in recientes)
                            _FilaSesion(
                              controlador: c,
                              sesion: s,
                              color: C.mute,
                              alTocar: alAbrir,
                              cuando: ahora.difference(s.movimiento!),
                            ),
                        ],
                      ],
                    ),
                  ),
          ),
        ],
      );
    },
  );
}

class _Cabecera extends StatelessWidget {
  const _Cabecera({
    required this.conectada,
    this.actualizando = false,
    this.alAjustes,
    this.hayVersion = false,
  });

  final bool conectada;

  /// Se ve lo último guardado y aún no llegó nada nuevo: ni «conectada» ni «sin conexión» sería cierto.
  final bool actualizando;
  final VoidCallback? alAjustes;
  final bool hayVersion;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.fromLTRB(14, 12, 14, 8),
    child: Row(
      children: [
        Expanded(
          child: Text(
            T.tabAtencion,
            style: Theme.of(context).textTheme.titleLarge,
          ),
        ),
        Icon(
          Icons.circle,
          size: 8,
          color: conectada ? C.ok : (actualizando ? C.warn : C.bad),
        ),
        const SizedBox(width: 6),
        Text(
          conectada
              ? T.pcConectada
              : (actualizando ? T.actualizando : T.sinConexionPc),
          style: Theme.of(context).textTheme.bodySmall,
        ),
        if (alAjustes != null)
          IconButton(
            tooltip: T.ajustes,
            onPressed: alAjustes,
            icon: Badge(
              isLabelVisible: hayVersion,
              backgroundColor: C.accent,
              child: Icon(Icons.settings_outlined, size: 20, color: C.mute),
            ),
            constraints: const BoxConstraints(minWidth: 48, minHeight: 48),
          ),
      ],
    ),
  );
}

/// Encabezado de uno de los dos bloques de la pestaña: más marcado que un simple rótulo, para que se vea dónde termina
/// lo que necesita a la persona y dónde empieza lo que solo está en marcha.
class _Bloque extends StatelessWidget {
  const _Bloque(this.titulo, this.cantidad, this.color, {this.ayuda});

  final String titulo;
  final int cantidad;
  final Color color;
  final String? ayuda;

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    return Padding(
      padding: const EdgeInsets.fromLTRB(14, 18, 14, 8),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              Container(
                width: 4,
                height: 16,
                decoration: BoxDecoration(
                  color: color,
                  borderRadius: BorderRadius.circular(2),
                ),
              ),
              const SizedBox(width: 8),
              Text(titulo, style: tt.titleSmall),
              const SizedBox(width: 8),
              Text('$cantidad', style: tt.bodySmall),
            ],
          ),
          if (ayuda != null)
            Padding(
              padding: const EdgeInsets.only(left: 12, top: 2),
              child: Text(ayuda!, style: tt.bodySmall),
            ),
        ],
      ),
    );
  }
}

BoxDecoration get _tarjeta => BoxDecoration(
  color: C.surface,
  border: Border.all(color: C.line),
  borderRadius: BorderRadius.circular(10),
);

class _FilaPermiso extends StatelessWidget {
  const _FilaPermiso({required this.controlador, required this.permiso});

  final Controlador controlador;
  final Permiso permiso;

  Future<void> _decidir(BuildContext context, bool permitir) async {
    final mensajes = ScaffoldMessenger.of(context);
    try {
      await controlador.decidir(permiso, permitir);
    } on SinConfirmar {
      // no se identificó: la fila sigue como estaba
    } catch (_) {
      mensajes.showSnackBar(SnackBar(content: Text(T.noSePudoDecidir)));
    }
  }

  @override
  Widget build(BuildContext context) {
    final sesion =
        controlador.nombreDeSesion(permiso.sesion) ?? T.sesionSinNombre;
    final tt = Theme.of(context).textTheme;
    return Container(
      margin: const EdgeInsets.fromLTRB(14, 0, 14, 8),
      decoration: _tarjeta,
      child: InkWell(
        borderRadius: BorderRadius.circular(10),
        onTap: () => mostrarHojaPermiso(context, controlador, permiso),
        child: Padding(
          padding: const EdgeInsets.fromLTRB(12, 10, 12, 10),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Row(
                children: [
                  Flexible(
                    child: Text(
                      sesion,
                      overflow: TextOverflow.ellipsis,
                      style: tt.titleMedium,
                    ),
                  ),
                  const SizedBox(width: 8),
                  Text(
                    permiso.esPregunta ? T.pregunta : permiso.herramienta,
                    style: TextStyle(color: C.accent, fontSize: 11),
                  ),
                ],
              ),
              const SizedBox(height: 3),
              // Lo que se va a aprobar se ve entero (hasta 5 líneas) antes de poder tocar «Permitir»; con el ✓ al costado
              // se aprobaba sin haber leído el comando.
              Text(
                permiso.resumen,
                maxLines: 5,
                overflow: TextOverflow.ellipsis,
                style: tt.bodySmall?.copyWith(fontFamily: 'monospace'),
              ),
              if (permiso.esPregunta)
                Text(
                  T.responder,
                  style: TextStyle(color: C.accent, fontSize: 12),
                )
              else ...[
                const SizedBox(height: 10),
                Row(
                  children: [
                    Expanded(
                      child: OutlinedButton.icon(
                        key: const Key('permiso-rechazar'),
                        onPressed: () => _decidir(context, false),
                        icon: Icon(Icons.close, size: 18, color: C.bad),
                        label: Text(T.rechazar),
                        style: OutlinedButton.styleFrom(
                          minimumSize: const Size(48, 48),
                        ),
                      ),
                    ),
                    // Bien separados: son opuestos y un dedo torpe no tiene que poder confundirlos.
                    const SizedBox(width: 20),
                    Expanded(
                      child: FilledButton.icon(
                        key: const Key('permiso-permitir'),
                        onPressed: () => _decidir(context, true),
                        icon: const Icon(Icons.check, size: 18),
                        label: Text(T.permitir),
                        style: FilledButton.styleFrom(
                          minimumSize: const Size(48, 48),
                        ),
                      ),
                    ),
                  ],
                ),
              ],
            ],
          ),
        ),
      ),
    );
  }
}

/// Un orquestador en Atención: su nombre y qué toca ahora («Te espera un permiso», «Listo para revisar», «Trabajando»).
/// Un toque abre su pantalla.
class _FilaOrq extends StatelessWidget {
  const _FilaOrq({
    required this.orq,
    required this.sigue,
    required this.color,
    this.alTocar,
  });

  final Orq orq;
  final QueSigue sigue;
  final Color color;
  final void Function(Orq)? alTocar;

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    return Container(
      margin: const EdgeInsets.fromLTRB(14, 0, 14, 8),
      decoration: _tarjeta,
      child: InkWell(
        key: Key('atencion-orq-${orq.id}'),
        borderRadius: BorderRadius.circular(10),
        onTap: alTocar == null ? null : () => alTocar!(orq),
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 10),
          child: Row(
            children: [
              Icon(Icons.hub_outlined, size: 16, color: color),
              const SizedBox(width: 10),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      orq.nombre,
                      overflow: TextOverflow.ellipsis,
                      style: tt.titleMedium,
                    ),
                    Text(
                      '${T.orqEtiqueta} · ${sigue.titulo}',
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: tt.bodySmall,
                    ),
                  ],
                ),
              ),
              Icon(Icons.chevron_right, size: 18, color: C.mute),
            ],
          ),
        ),
      ),
    );
  }
}

class _FilaSesion extends StatelessWidget {
  const _FilaSesion({
    required this.controlador,
    required this.sesion,
    required this.color,
    this.alTocar,
    this.cuando,
  });

  final Controlador controlador;
  final Sesion sesion;
  final Color color;
  final void Function(Sesion)? alTocar;

  /// Hace cuánto se movió, para las que no están trabajando: dice más que «lista» o «terminó».
  final Duration? cuando;

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    final ws = controlador.nombreDeWorkspace(sesion.workspace);
    return Container(
      margin: const EdgeInsets.fromLTRB(14, 0, 14, 8),
      decoration: _tarjeta,
      child: InkWell(
        borderRadius: BorderRadius.circular(10),
        onTap: alTocar == null ? null : () => alTocar!(sesion),
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 10),
          child: Row(
            children: [
              Icon(iconoEstado(sesion, false), size: 16, color: color),
              const SizedBox(width: 10),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      sesion.rotulo,
                      overflow: TextOverflow.ellipsis,
                      style: tt.titleMedium,
                    ),
                    Text(
                      [
                        ?ws,
                        if (cuando != null)
                          T.haceDesde(cuando!)
                        else if (sesion.detalle.isNotEmpty)
                          sesion.detalle,
                      ].join(' · '),
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: tt.bodySmall,
                    ),
                    if (sesion.agentes.isNotEmpty)
                      Padding(
                        padding: const EdgeInsets.only(top: 6),
                        child: Row(
                          children: [
                            Icon(
                              Icons.smart_toy_outlined,
                              size: 14,
                              color: C.accent,
                            ),
                            const SizedBox(width: 6),
                            Text(
                              T.agentesEnMarcha(sesion.agentes.length),
                              style: tt.bodySmall,
                            ),
                          ],
                        ),
                      ),
                  ],
                ),
              ),
              Text(
                sesion.perfil.toUpperCase(),
                style: TextStyle(
                  color: sesion.perfil == 'work' ? C.work : C.personal,
                  fontSize: 10,
                  letterSpacing: 0.5,
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class _Vacio extends StatelessWidget {
  const _Vacio({required this.cargando});

  final bool cargando;

  @override
  Widget build(BuildContext context) {
    if (cargando) {
      return const Center(child: CircularProgressIndicator(strokeWidth: 2));
    }
    final tt = Theme.of(context).textTheme;
    return Center(
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 32),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Icon(Icons.check_circle_outline, size: 40, color: C.mute),
            const SizedBox(height: 12),
            Text(T.todoTranquilo, style: tt.titleMedium),
            const SizedBox(height: 6),
            Text(
              T.todoTranquiloDetalle,
              textAlign: TextAlign.center,
              style: tt.bodySmall,
            ),
          ],
        ),
      ),
    );
  }
}

/// «N agentes en marcha» en lo alto: cuántos subagentes corren en total, sumando todas las sesiones. No se ve si no hay.
class _TotalAgentes extends StatelessWidget {
  const _TotalAgentes({required this.sesiones});

  final List<Sesion> sesiones;

  @override
  Widget build(BuildContext context) {
    final n = sesiones.fold<int>(0, (a, s) => a + s.agentes.length);
    if (n == 0) return const SizedBox.shrink();
    return Container(
      margin: const EdgeInsets.fromLTRB(14, 0, 14, 10),
      constraints: const BoxConstraints(minHeight: 44),
      padding: const EdgeInsets.symmetric(horizontal: 14),
      decoration: BoxDecoration(
        color: C.raised,
        border: Border.all(color: C.line),
        borderRadius: BorderRadius.circular(14),
      ),
      child: Row(
        children: [
          Icon(Icons.smart_toy_outlined, size: 18, color: C.accent),
          const SizedBox(width: 10),
          Text(
            T.agentesEnMarcha(n),
            style: TextStyle(
              color: C.fg,
              fontWeight: FontWeight.w600,
              fontSize: 13,
            ),
          ),
        ],
      ),
    );
  }
}
