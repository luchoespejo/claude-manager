import 'package:flutter/material.dart';

import '../api.dart';
import '../modelos.dart';
import '../textos.dart';
import '../theme.dart';
import '../tiempo.dart';
import '../widgets.dart';

/// Pestaña Historial: las conversaciones anteriores de la carpeta de la sesión. Hoy solo se listan: abrir una en solo
/// lectura necesita una ruta nueva en el servidor, y retomarla se le pide a Claude en el chat.
class Historial extends StatelessWidget {
  const Historial({super.key, required this.api, required this.sesion});

  final Api api;
  final Sesion sesion;

  Future<List<Conversacion>> _pedir() async {
    final l = await api.obtener('/api/sessions/${sesion.id}/chats') as List;
    return [for (final x in l) Conversacion.desde(x as Map<String, dynamic>)];
  }

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    return Carga<List<Conversacion>>(
      pedir: _pedir,
      dibujar: (context, lista) => Column(
        children: [
          Expanded(
            child: lista.isEmpty
                ? Center(child: Text(T.sinConversaciones, style: tt.bodySmall))
                : ListView(
                    padding: const EdgeInsets.fromLTRB(14, 12, 14, 12),
                    children: [
                      Padding(
                        padding: const EdgeInsets.only(bottom: 6),
                        child: Text(
                          '${T.conversaciones.toUpperCase()}  ${lista.length}',
                          style: TextStyle(
                            color: C.mute,
                            fontSize: 11,
                            letterSpacing: 0.6,
                          ),
                        ),
                      ),
                      for (final c in lista)
                        Container(
                          padding: const EdgeInsets.symmetric(vertical: 10),
                          decoration: BoxDecoration(
                            border: Border(bottom: BorderSide(color: C.line)),
                          ),
                          child: Row(
                            children: [
                              Expanded(
                                child: Column(
                                  crossAxisAlignment: CrossAxisAlignment.start,
                                  children: [
                                    Text(
                                      c.titulo.isEmpty ? c.id : c.titulo,
                                      maxLines: 2,
                                      overflow: TextOverflow.ellipsis,
                                    ),
                                    Text(hace(c.en), style: tt.bodySmall),
                                  ],
                                ),
                              ),
                              if (c.id == sesion.conversacion)
                                const Etiqueta(T.actual),
                            ],
                          ),
                        ),
                    ],
                  ),
          ),
          const PieAviso(T.avisoHistorial),
        ],
      ),
    );
  }
}
