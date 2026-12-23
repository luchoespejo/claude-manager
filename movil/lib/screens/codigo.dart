import 'package:flutter/material.dart';

import '../controlador.dart';
import '../modelos.dart';
import '../textos.dart';
import '../theme.dart';
import '../widgets.dart';

/// Lo que se dice de una sesión en su fila. Un permiso abierto manda sobre el estado que informa el servidor,
/// porque es lo que la persona puede resolver ya. Se arma acá y no en el servidor para que los textos queden en la app.
String textoEstado(Sesion s, Permiso? permiso) {
  if (permiso != null) return '${T.pidePermiso}: ${permiso.resumen}';
  if (!s.viva) return T.detenida;
  if (s.estado == 'attention') return T.esperaRespuesta;
  if (s.estado == 'working') {
    return s.detalle.isEmpty ? T.trabajando : '${T.trabajando} · ${s.detalle}';
  }
  return s.detalle;
}

/// Ícono del estado de una sesión. El color solo no alcanza (no se distingue con daltonismo ni con poca luz): cada
/// estado tiene además su forma.
IconData iconoEstado(Sesion s, bool conPermiso) {
  if (conPermiso || s.estado == 'attention') return Icons.error_outline;
  if (!s.viva) return Icons.stop_circle_outlined;
  return s.estado == 'working' ? Icons.sync : Icons.check_circle_outline;
}

Color _colorEstado(Sesion s, bool conPermiso) {
  if (conPermiso || s.estado == 'attention') return C.warn;
  if (!s.viva) return C.mute;
  return s.estado == 'working' ? C.ok : C.mute;
}

/// Pestaña Código: las sesiones de Claude agrupadas por workspace, con una tira para filtrar por uno.
/// Los orquestadores tienen su pestaña y las terminales no se usan desde el celular.
class Codigo extends StatefulWidget {
  const Codigo({super.key, required this.controlador, this.alAbrir});

  final Controlador controlador;

  /// Se llama al tocar una sesión. La conversación entra en la etapa siguiente.
  final void Function(Sesion)? alAbrir;

  @override
  State<Codigo> createState() => _CodigoState();
}

class _CodigoState extends State<Codigo> {
  /// Id del workspace elegido en la tira; null = todos.
  String? _filtro;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: widget.controlador,
    builder: (context, _) {
      final c = widget.controlador;
      final sesiones = [
        for (final s in c.estado?.sesiones ?? const <Sesion>[])
          if (!s.esOrquestador && s.tipo == 'claude') s,
      ];
      final workspaces = [
        for (final w in c.estado?.workspaces ?? const <Workspace>[])
          if (sesiones.any((s) => s.workspace == w.id)) w,
      ];
      // Si el workspace elegido desapareció (se cerró su última sesión), vuelve a «Todos» en vez de mostrar vacío.
      final filtro = workspaces.any((w) => w.id == _filtro) ? _filtro : null;
      final permisoDe = {
        for (final p in c.permisos)
          if (!p.esPregunta) p.sesion: p,
      };
      final conPermisoPorWs = <String, int>{};
      for (final s in sesiones) {
        if (permisoDe.containsKey(s.id)) {
          conPermisoPorWs.update(s.workspace, (n) => n + 1, ifAbsent: () => 1);
        }
      }

      return Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Padding(
            padding: const EdgeInsets.fromLTRB(14, 12, 14, 8),
            child: Text(
              T.tabCodigo,
              style: Theme.of(context).textTheme.titleLarge,
            ),
          ),
          if (workspaces.isNotEmpty)
            SizedBox(
              height: 48,
              child: ListView(
                scrollDirection: Axis.horizontal,
                padding: const EdgeInsets.symmetric(horizontal: 14),
                children: [
                  _Ficha(
                    T.todos,
                    sesiones.length,
                    filtro == null,
                    () => setState(() => _filtro = null),
                  ),
                  for (final w in workspaces)
                    _Ficha(
                      w.nombre,
                      sesiones.where((s) => s.workspace == w.id).length,
                      filtro == w.id,
                      () => setState(() => _filtro = w.id),
                    ),
                ],
              ),
            ),
          Expanded(
            child: sesiones.isEmpty
                ? (c.error != null && !c.conectada
                      ? VistaError(
                          mensaje: T.sinConexionDetalle,
                          alReintentar: c.refrescar,
                        )
                      : _Vacio(cargando: c.estado == null && c.error == null))
                : ListView(
                    padding: const EdgeInsets.only(top: 6, bottom: 16),
                    children: [
                      for (final w in workspaces)
                        if (filtro == null || filtro == w.id) ...[
                          _Cabecera(
                            w.nombre,
                            sesiones.where((s) => s.workspace == w.id).length,
                            conPermisoPorWs[w.id] ?? 0,
                          ),
                          for (final s in sesiones.where(
                            (s) => s.workspace == w.id,
                          ))
                            _Fila(
                              sesion: s,
                              permiso: permisoDe[s.id],
                              alTocar: widget.alAbrir,
                            ),
                        ],
                    ],
                  ),
          ),
        ],
      );
    },
  );
}

class _Ficha extends StatelessWidget {
  const _Ficha(this.texto, this.cantidad, this.activa, this.alTocar);

  final String texto;
  final int cantidad;
  final bool activa;
  final VoidCallback alTocar;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.only(right: 8),
    // La pastilla se ve de 36 pero la zona que responde al toque llega a 48 dp.
    child: Semantics(
      button: true,
      selected: activa,
      child: InkWell(
        borderRadius: BorderRadius.circular(24),
        onTap: alTocar,
        child: Padding(
          padding: const EdgeInsets.symmetric(vertical: 6),
          child: Container(
            padding: const EdgeInsets.symmetric(horizontal: 12),
            alignment: Alignment.center,
            decoration: ShapeDecoration(
              color: activa ? C.accent.withValues(alpha: 0.16) : C.surface,
              shape: StadiumBorder(side: BorderSide(color: activa ? C.accent : C.line)),
            ),
            child: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                if (activa) ...[
                  Icon(Icons.check, size: 14, color: C.accent),
                  const SizedBox(width: 4),
                ],
                Text(
                  '$texto $cantidad',
                  style: TextStyle(color: activa ? C.accent : C.mute, fontSize: 12),
                ),
              ],
            ),
          ),
        ),
      ),
    ),
  );
}

class _Cabecera extends StatelessWidget {
  const _Cabecera(this.nombre, this.cantidad, this.conPermiso);

  final String nombre;
  final int cantidad;
  final int conPermiso;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.fromLTRB(14, 14, 14, 6),
    child: Row(
      children: [
        Text(
          nombre.toUpperCase(),
          style: TextStyle(
            color: C.mute,
            fontSize: 11,
            letterSpacing: 0.6,
          ),
        ),
        const SizedBox(width: 8),
        Text('$cantidad', style: TextStyle(color: C.mute, fontSize: 11)),
        const Spacer(),
        if (conPermiso > 0)
          Text(
            T.pidenPermiso(conPermiso),
            style: TextStyle(color: C.warn, fontSize: 11),
          ),
      ],
    ),
  );
}

class _Fila extends StatelessWidget {
  const _Fila({
    required this.sesion,
    required this.permiso,
    required this.alTocar,
  });

  final Sesion sesion;
  final Permiso? permiso;
  final void Function(Sesion)? alTocar;

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    return Container(
      margin: const EdgeInsets.fromLTRB(14, 0, 14, 8),
      decoration: BoxDecoration(
        color: C.surface,
        border: Border.all(color: C.line),
        borderRadius: BorderRadius.circular(10),
      ),
      child: InkWell(
        borderRadius: BorderRadius.circular(10),
        onTap: alTocar == null ? null : () => alTocar!(sesion),
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 10),
          child: Row(
            children: [
              Icon(
                iconoEstado(sesion, permiso != null),
                size: 16,
                color: _colorEstado(sesion, permiso != null),
              ),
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
                      textoEstado(sesion, permiso),
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: tt.bodySmall,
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
            Icon(Icons.terminal, size: 40, color: C.mute),
            const SizedBox(height: 12),
            Text(T.sinSesiones, style: tt.titleMedium),
            const SizedBox(height: 6),
            Text(
              T.sinSesionesDetalle,
              textAlign: TextAlign.center,
              style: tt.bodySmall,
            ),
          ],
        ),
      ),
    );
  }
}
