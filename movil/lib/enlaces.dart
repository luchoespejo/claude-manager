import 'package:flutter/gestures.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:url_launcher/url_launcher.dart';

import 'textos.dart';
import 'theme.dart';

/// Abrir un enlace en el navegador del celular. Es una variable para que las pruebas no necesiten un teléfono.
Future<bool> Function(Uri) abrirEnNavegador = (u) =>
    launchUrl(u, mode: LaunchMode.externalApplication);

final _url = RegExp(r'https?://[^\s<>"\)\]]+');

/// Solo `http` y `https`. Un enlace de otro tipo (`intent:`, `file:`, `javascript:`…) puede venir en un texto cualquiera y no
/// se abre desde acá: el chat muestra lo que escribe Claude o lo que pega la persona.
bool esEnlaceSeguro(String? texto) {
  final u = texto == null ? null : Uri.tryParse(texto.trim());
  return u != null &&
      (u.scheme == 'http' || u.scheme == 'https') &&
      u.host.isNotEmpty;
}

/// Tocar un enlace ofrece abrirlo o copiarlo, que es lo que la app vieja ya hacía: abrir a ciegas un enlace que escribió otro no es buena idea.
Future<void> mostrarHojaEnlace(BuildContext context, String? href) async {
  if (!esEnlaceSeguro(href)) return;
  final url = href!.trim();
  await showModalBottomSheet<void>(
    context: context,
    backgroundColor: C.surface,
    builder: (hoja) => SafeArea(
      child: Padding(
        padding: const EdgeInsets.fromLTRB(16, 16, 16, 12),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            SelectableText(
              url,
              style: TextStyle(
                fontFamily: 'monospace',
                fontSize: 12,
                color: C.accent,
              ),
            ),
            const SizedBox(height: 14),
            Row(
              children: [
                Expanded(
                  child: FilledButton(
                    onPressed: () {
                      Navigator.of(hoja).pop();
                      abrirEnNavegador(Uri.parse(url));
                    },
                    child: const Text(T.abrir),
                  ),
                ),
                const SizedBox(width: 10),
                Expanded(
                  child: OutlinedButton(
                    onPressed: () async {
                      final mensajes = ScaffoldMessenger.of(context);
                      Navigator.of(hoja).pop();
                      await Clipboard.setData(ClipboardData(text: url));
                      mensajes.showSnackBar(
                        const SnackBar(content: Text(T.enlaceCopiado)),
                      );
                    },
                    child: const Text(T.copiar),
                  ),
                ),
              ],
            ),
          ],
        ),
      ),
    ),
  );
}

/// Texto plano donde las direcciones `http(s)://…` se pueden tocar (abrir o copiar). Para lo que escribe la persona, que no es markdown.
class TextoConEnlaces extends StatefulWidget {
  const TextoConEnlaces(this.texto, {super.key, this.estilo});

  final String texto;
  final TextStyle? estilo;

  @override
  State<TextoConEnlaces> createState() => _TextoConEnlacesState();
}

class _TextoConEnlacesState extends State<TextoConEnlaces> {
  final _reconocedores = <TapGestureRecognizer>[];

  void _soltar() {
    for (final r in _reconocedores) {
      r.dispose();
    }
    _reconocedores.clear();
  }

  @override
  void dispose() {
    _soltar();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    _soltar();
    final spans = <InlineSpan>[];
    var desde = 0;
    for (final m in _url.allMatches(widget.texto)) {
      if (m.start > desde) {
        spans.add(TextSpan(text: widget.texto.substring(desde, m.start)));
      }
      final enlace = m.group(0)!;
      final r = TapGestureRecognizer()
        ..onTap = () => mostrarHojaEnlace(context, enlace);
      _reconocedores.add(r);
      spans.add(
        TextSpan(
          text: enlace,
          style: TextStyle(
            color: C.accent,
            decoration: TextDecoration.underline,
          ),
          recognizer: r,
        ),
      );
      desde = m.end;
    }
    if (desde < widget.texto.length) {
      spans.add(TextSpan(text: widget.texto.substring(desde)));
    }
    // SelectableText no le pasa los toques a los enlaces; SelectionArea + Text.rich deja seleccionar y tocar.
    return SelectionArea(
      child: Text.rich(TextSpan(style: widget.estilo, children: spans)),
    );
  }
}
