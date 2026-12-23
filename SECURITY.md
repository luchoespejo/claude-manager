# Seguridad

Claude Manager corre en tu máquina y maneja terminales de Claude Code, así que un fallo de seguridad puede dar acceso a tus
cuentas y archivos. Se toma en serio.

## Cómo reportar una vulnerabilidad

**No abras un issue público.** Usá el reporte privado de GitHub: en la pestaña *Security* del repositorio, *Report a
vulnerability*. Incluí qué pasa, cómo reproducirlo y qué versión usás (está en Ajustes › Acerca de).

Se responde lo antes posible y se coordina la corrección antes de publicar nada.

## Qué se considera vulnerabilidad

- Salir de la carpeta de una sesión o leer archivos sensibles (claves, tokens, credenciales) por la interfaz o por el acceso remoto.
- Acceder al servidor sin la clave, desde otra máquina o desde una página web ajena.
- Que un endpoint remoto haga más de lo que la lista de rutas permitidas dice.
- Que una clave o un token aparezca en un log, una respuesta o el repositorio.

## Cómo está pensado

- El servidor escucha solo en `127.0.0.1`.
- El acceso remoto pasa por un único filtro (`internal/remote/remote.go`) con una lista cerrada de rutas: un endpoint nuevo nace
  cerrado y abrirlo es una decisión explícita con su test.
- Las cuentas, los tokens y el estado de cada máquina no entran al repositorio.

El detalle está en [docs/ARQUITECTURA.md](docs/ARQUITECTURA.md).
