# Claude Manager en el celular

App Flutter (Android) para seguir y manejar desde el celular las sesiones de Claude Code que corren en la PC. No ejecuta nada
por su cuenta: habla con el servidor de Claude Manager de la PC por Tailscale. La visión general está en el
[README principal](../README.md) y el contrato con el servidor en [../docs/ARQUITECTURA.md](../docs/ARQUITECTURA.md).

## Qué hace

- Lista de sesiones con su estado, y conversación en vivo con permisos y preguntas de Claude.
- Tablero de Jira por cuenta, con la vista de sprint y las novedades.
- Dictado por voz: directo a Groq con una clave guardada en el almacenamiento seguro del teléfono, y con respaldo en el Whisper de la PC.
- Adjuntar imágenes y archivos (PDF, texto y Office) a una sesión, con lista blanca de tipos.
- Archivos y git en solo lectura. Todo lo que cambia algo pasa por el chat de la sesión.

## Vincular con la PC

En la PC: Ajustes › Celular y remoto (requiere Tailscale). Muestra un QR; en la app, escanearlo desde la pantalla de conexión.
La app guarda la dirección y la clave en el teléfono y puede protegerse con un bloqueo propio.

## Desarrollo

Requiere Flutter (Dart `^3.13`) y el SDK de Android.

```
flutter pub get
flutter analyze
flutter test
flutter build apk --release    # build/app/outputs/flutter-apk/app-release.apk
```

Los tests de la app no necesitan la PC: usan servidores falsos. El APK de release se firma hoy con la clave de debug, así que sirve
para uso propio pero no para distribuirlo.

## Estructura

```
lib/
├── main.dart, theme.dart, textos.dart   arranque, tema y textos de la interfaz
├── api.dart, controlador.dart           conexión con el servidor y estado de las sesiones
├── chat.dart, modelos.dart              conversación y modelos de datos
├── dictado.dart, groq.dart              dictado por voz
├── imagen.dart                          imágenes y archivos adjuntos
├── jira_foco.dart, sprint_jira.dart     tarjetas y sprint de Jira
└── screens/                             una pantalla por archivo
test/                                    pruebas de la app
```
