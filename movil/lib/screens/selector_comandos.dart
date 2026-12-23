import 'package:flutter/material.dart';

import '../modelos.dart';
import '../textos.dart';
import '../theme.dart';

/// Lista de skills y comandos que aparece sobre la caja del chat cuando lo escrito empieza con «/» y todavía no tiene
/// espacio: la propia caja es el buscador. Tocar una fila deja `/nombre ` escrito. No toma el foco, así el teclado no se
/// cierra.
class SelectorComandos extends StatelessWidget {
  const SelectorComandos({
    super.key,
    required this.comandos,
    required this.consulta,
    required this.alElegir,
    this.error = false,
  });

  /// `null` mientras se trae de la PC.
  final List<Comando>? comandos;
  final String consulta;
  final void Function(Comando) alElegir;
  final bool error;

  @override
  Widget build(BuildContext context) {
    final tt = Theme.of(context).textTheme;
    final lista = comandos == null
        ? null
        : filtrarComandos(comandos!, consulta);
    // Como mucho el 40 % de lo que deja libre el teclado: la lista no puede dejar el chat en cero.
    final libre =
        MediaQuery.sizeOf(context).height -
        MediaQuery.viewInsetsOf(context).bottom;
    return Container(
      constraints: BoxConstraints(maxHeight: libre * 0.4),
      margin: const EdgeInsets.fromLTRB(10, 0, 10, 6),
      decoration: BoxDecoration(
        color: C.surface,
        borderRadius: BorderRadius.circular(14),
        border: Border.all(color: C.line),
      ),
      child: error
          ? Padding(
              padding: const EdgeInsets.all(14),
              child: Text(T.comandosError, style: tt.bodySmall),
            )
          : lista == null
          ? const Padding(
              padding: EdgeInsets.all(14),
              child: Center(child: CircularProgressIndicator(strokeWidth: 2)),
            )
          : lista.isEmpty
          ? Padding(
              padding: const EdgeInsets.all(14),
              child: Text(
                T.comandosNada(consulta.replaceFirst('/', '')),
                style: tt.bodySmall,
              ),
            )
          : ListView.builder(
              shrinkWrap: true,
              padding: const EdgeInsets.symmetric(vertical: 4),
              itemCount: lista.length,
              itemBuilder: (_, i) {
                final c = lista[i];
                return InkWell(
                  key: ValueKey('comando-${c.nombre}'),
                  onTap: () => alElegir(c),
                  child: ConstrainedBox(
                    constraints: const BoxConstraints(minHeight: 44),
                    child: Padding(
                      padding: const EdgeInsets.symmetric(
                        horizontal: 12,
                        vertical: 6,
                      ),
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Row(
                            children: [
                              Flexible(
                                child: Text(
                                  '/${c.nombre}',
                                  overflow: TextOverflow.ellipsis,
                                  style: tt.titleSmall,
                                ),
                              ),
                              if (c.pista.isNotEmpty) ...[
                                const SizedBox(width: 8),
                                Flexible(
                                  child: Text(
                                    c.pista,
                                    overflow: TextOverflow.ellipsis,
                                    style: tt.bodySmall,
                                  ),
                                ),
                              ],
                              const Spacer(),
                              Text(
                                c.tipo,
                                style: TextStyle(color: C.mute, fontSize: 10),
                              ),
                            ],
                          ),
                          if (c.descripcion.isNotEmpty)
                            Text(
                              c.descripcion,
                              maxLines: 2,
                              overflow: TextOverflow.ellipsis,
                              style: tt.bodySmall,
                            ),
                        ],
                      ),
                    ),
                  ),
                );
              },
            ),
    );
  }
}
