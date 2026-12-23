# Software y tipografías de terceros

Lo que viene incluido en Claude Manager y no es propio. Las dependencias que se bajan al compilar están en `go.mod`, `escritorio/Cargo.lock`,
`movil/pubspec.lock` y `web/chat/package-lock.json`, cada una con su licencia.

| Qué | Dónde | Licencia |
|---|---|---|
| Teclado y caracteres de recuadro de [tty7](https://github.com/l0ng-ai/tty7), modificados | `escritorio/src/tty7/` | Apache-2.0 ([texto](escritorio/src/tty7/LICENSE)) |
| Motor de terminal de [Alacritty](https://github.com/alacritty/alacritty), en la copia de tty7 | dependencia de `escritorio/` | Apache-2.0 |
| [GPUI](https://github.com/zed-industries/zed), con sus sombreadores compilados | dependencia de `escritorio/` y `escritorio/recursos/sombreadores/` | Apache-2.0 |
| xterm.js, marked, DOMPurify y qrcode-generator | `internal/web/static/vendor/` | MIT; DOMPurify, Apache-2.0 o MPL-2.0 |
| Figtree, JetBrains Mono, Cascadia Code, Fira Code, Source Code Pro, IBM Plex Mono, Geist Mono, Victor Mono, Roboto Mono, Inconsolata, Commit Mono y Maple Mono | `escritorio/recursos/fuentes/` y `internal/web/static/vendor/fonts/` | [SIL Open Font License 1.1](https://openfontlicense.org) |
| Hack | ídem | MIT, más las licencias de Bitstream Vera y DejaVu |
| Ubuntu Mono | ídem | Ubuntu Font Licence 1.0 |
| Meslo LG, de Nerd Fonts | `internal/web/static/fonts/` | Apache-2.0 |

Las versiones y el origen de lo de la interfaz web están en `internal/web/static/vendor/README.md`.

## Inspiración

Algunas ideas y partes vienen de [Alethe](https://github.com/Kc1t/alethe-agents), de Kauã Miguel y colaboradores (AGPL-3.0-or-later).

## Marcas

Claude y Claude Code son marcas de Anthropic. Este proyecto es independiente y no está avalado por Anthropic.
