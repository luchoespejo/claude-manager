import 'package:flutter/material.dart';
import 'package:shared_preferences/shared_preferences.dart';

import 'idioma.dart';

/// Una paleta completa del celular. Los colores de estado (ok, warn, bad) y de cuenta (work, personal) cambian con la
/// paleta porque un verde o un naranja pensados para fondo oscuro no se leen sobre uno claro.
class Paleta {
  const Paleta({
    required this.id,
    required this.nombre,
    required this.oscura,
    required this.bg,
    required this.surface,
    required this.raised,
    required this.line,
    required this.fg,
    required this.mute,
    required this.accent,
    required this.ok,
    required this.warn,
    required this.bad,
    required this.work,
    required this.personal,
  });

  final String id;
  final String nombre;

  String get rotulo => switch (id) {
    'oscuro' => tr(nombre, 'Dark'),
    'marfil' => tr(nombre, 'Ivory'),
    'claro' => tr(nombre, 'Light'),
    'grafito' => tr(nombre, 'Graphite'),
    'oceano' => tr(nombre, 'Ocean'),
    _ => nombre,
  };
  final bool oscura;
  final Color bg, surface, raised, line, fg, mute, accent;
  final Color ok, warn, bad, work, personal;
}

/// Paletas disponibles. «oscuro» es la aprobada en la maqueta original; «marfil» es la clara cálida que se eligió.
const paletas = <Paleta>[
  Paleta(
    id: 'oscuro', nombre: 'Oscuro', oscura: true,
    bg: Color(0xFF0A0D13), surface: Color(0xFF10141D), raised: Color(0xFF171C27), line: Color(0xFF242A38),
    fg: Color(0xFFE5E8EF), mute: Color(0xFF8C94A5), accent: Color(0xFF8F9CF6),
    ok: Color(0xFF4FBF8C), warn: Color(0xFFDFA748), bad: Color(0xFFEC7972),
    work: Color(0xFFEE9159), personal: Color(0xFF69ACEE),
  ),
  Paleta(
    id: 'marfil', nombre: 'Marfil', oscura: false,
    bg: Color(0xFFF4EFE3), surface: Color(0xFFFBF8F0), raised: Color(0xFFF1EBDC), line: Color(0xFFE2DAC6),
    fg: Color(0xFF231F16), mute: Color(0xFF6B6350), accent: Color(0xFF1F6F6B),
    ok: Color(0xFF2E7D4F), warn: Color(0xFF96620A), bad: Color(0xFFB3412F),
    work: Color(0xFFB85C1E), personal: Color(0xFF2B6CB0),
  ),
  Paleta(
    id: 'claro', nombre: 'Claro', oscura: false,
    bg: Color(0xFFF2F3F7), surface: Color(0xFFFFFFFF), raised: Color(0xFFF5F6FA), line: Color(0xFFE1E4EC),
    fg: Color(0xFF161A25), mute: Color(0xFF626A7C), accent: Color(0xFF4453C4),
    ok: Color(0xFF1D8759), warn: Color(0xFF9C6400), bad: Color(0xFFBF3F39),
    work: Color(0xFFC9652A), personal: Color(0xFF2B78C8),
  ),
  Paleta(
    id: 'grafito', nombre: 'Grafito', oscura: true,
    bg: Color(0xFF111214), surface: Color(0xFF17181B), raised: Color(0xFF1E2024), line: Color(0xFF2B2D33),
    fg: Color(0xFFE8E8E6), mute: Color(0xFF9A9A98), accent: Color(0xFFE0B25A),
    ok: Color(0xFF5FBF8A), warn: Color(0xFFE0B25A), bad: Color(0xFFEC7972),
    work: Color(0xFFEE9159), personal: Color(0xFF69ACEE),
  ),
  Paleta(
    id: 'oceano', nombre: 'Océano', oscura: true,
    bg: Color(0xFF0A1114), surface: Color(0xFF0F181C), raised: Color(0xFF152229), line: Color(0xFF1F3138),
    fg: Color(0xFFE3EEF0), mute: Color(0xFF8AA0A6), accent: Color(0xFF5CC8D7),
    ok: Color(0xFF5FBF8A), warn: Color(0xFFE0B25A), bad: Color(0xFFEC7972),
    work: Color(0xFFEE9159), personal: Color(0xFF69ACEE),
  ),
];

/// Tokens del diseño sobrio aprobado. Leen la paleta activa: no son constantes, así que quien los use no puede ir
/// dentro de un `const`. Al cambiar de tema se redibuja todo el árbol (ver `redibujarTodo`).
class C {
  static Paleta _p = paletas.first;

  static Paleta get paleta => _p;
  static void usar(Paleta p) => _p = p;

  static Color get bg => _p.bg;
  static Color get surface => _p.surface;
  static Color get raised => _p.raised;
  static Color get line => _p.line;
  static Color get fg => _p.fg;
  static Color get mute => _p.mute;
  static Color get accent => _p.accent;
  static Color get ok => _p.ok;
  static Color get warn => _p.warn;
  static Color get bad => _p.bad;
  static Color get work => _p.work;
  static Color get personal => _p.personal;

  /// Texto sobre el color de acento: en las paletas oscuras el acento es claro y lleva texto oscuro; en las claras al revés.
  static Color get onAccent => _p.oscura ? _p.bg : const Color(0xFFFFFFFF);
}

/// Tema elegido: «sistema» sigue el modo claro/oscuro del teléfono; el resto es el id de una paleta.
class TemaApp {
  static const _clave = 'tema_app';
  static final elegido = ValueNotifier<String>('sistema');

  static Future<void> cargar() async {
    try {
      final p = await SharedPreferences.getInstance();
      elegido.value = p.getString(_clave) ?? 'sistema';
    } catch (_) {}
  }

  static Future<void> elegir(String id) async {
    elegido.value = id;
    try {
      final p = await SharedPreferences.getInstance();
      await p.setString(_clave, id);
    } catch (_) {}
  }

  /// La paleta que corresponde hoy. Con «sistema»: Oscuro de noche y Marfil de día.
  static Paleta resolver(Brightness sistema) {
    if (elegido.value == 'sistema') {
      return paletas.firstWhere((p) => p.id == (sistema == Brightness.dark ? 'oscuro' : 'marfil'));
    }
    return paletas.firstWhere((p) => p.id == elegido.value, orElse: () => paletas.first);
  }
}

/// Marca todos los widgets para reconstruirse. Hace falta porque los colores `C.*` se leen al construir: un widget que
/// no depende del tema no se enteraría del cambio.
void redibujarTodo() {
  void visitar(Element e) {
    e.markNeedsBuild();
    e.visitChildren(visitar);
  }

  WidgetsBinding.instance.rootElement?.visitChildren(visitar);
}

/// Letra base de 13 px: con más tamaño, en 390 px de ancho, las filas dejan de entrar en una línea.
TextStyle get _base => TextStyle(color: C.fg, fontSize: 13, height: 1.35);

ThemeData buildTheme() {
  final scheme = ColorScheme(
    brightness: C.paleta.oscura ? Brightness.dark : Brightness.light,
    surface: C.surface,
    primary: C.accent,
    onPrimary: C.onAccent,
    secondary: C.ok,
    onSecondary: C.onAccent,
    error: C.bad,
    onError: C.onAccent,
    onSurface: C.fg,
  );
  return ThemeData(
    useMaterial3: true,
    colorScheme: scheme,
    scaffoldBackgroundColor: C.bg,
    canvasColor: C.bg,
    dividerColor: C.line,
    textTheme: TextTheme(
      bodyMedium: _base,
      bodySmall: TextStyle(color: C.mute, fontSize: 12, height: 1.35),
      titleMedium: TextStyle(
        color: C.fg,
        fontSize: 14,
        fontWeight: FontWeight.w600,
      ),
      titleLarge: TextStyle(
        color: C.fg,
        fontSize: 19,
        fontWeight: FontWeight.w600,
        letterSpacing: -0.2,
      ),
    ),
    navigationBarTheme: NavigationBarThemeData(
      backgroundColor: C.surface,
      indicatorColor: Colors.transparent,
      height: 58,
      labelTextStyle: WidgetStateProperty.resolveWith(
        (s) => TextStyle(
          fontSize: 11,
          color: s.contains(WidgetState.selected) ? C.accent : C.mute,
        ),
      ),
      iconTheme: WidgetStateProperty.resolveWith(
        (s) => IconThemeData(
          size: 22,
          color: s.contains(WidgetState.selected) ? C.accent : C.mute,
        ),
      ),
    ),
  );
}

const mono = TextStyle(fontFamily: 'monospace', fontSize: 12);
