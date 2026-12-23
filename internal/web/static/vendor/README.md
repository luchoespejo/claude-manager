# Dependencias embebidas

Copias exactas de lo que antes se pedía a un CDN. Van dentro del binario (`go:embed`), así la interfaz anda sin internet.
Para actualizar una, bajá la versión nueva con la misma ruta y probá la UI.

| Archivo | Origen | Licencia |
|---|---|---|
| `xterm/xterm.js`, `xterm.css` | `@xterm/xterm@5.5.0` | MIT |
| `xterm/addon-fit.js` | `@xterm/addon-fit@0.10.0` | MIT |
| `xterm/addon-webgl.js` | `@xterm/addon-webgl@0.18.0` | MIT |
| `marked.min.js` | `marked@12.0.2` | MIT |
| `purify.min.js` | `dompurify@3.1.6` | Apache-2.0 / MPL-2.0 |
| `qrcode.min.js` | `qrcode-generator@1.4.4` | MIT |
| `fonts/Figtree.woff2`, `JetBrainsMono.woff2` | Google Fonts (subconjunto latin) | SIL OFL 1.1 |
| `fonts/CascadiaCode-*.woff2` | `@fontsource/cascadia-code@5.3.1` (latin, 400 y 700) | SIL OFL 1.1 |
| `fonts/FiraCode-*.woff2` | `@fontsource/fira-code@5.3.1` (latin, 400 y 700) | SIL OFL 1.1 |
| `fonts/SourceCodePro-*.woff2` | `@fontsource/source-code-pro@5.3.2` (latin, 400 y 700) | SIL OFL 1.1 |
| `fonts/Hack-*.woff2` | `hack-font@3.3.0` (`build/web/fonts/hack-*-subset.woff2`) | MIT (+ licencias de Bitstream Vera y DejaVu) |
| `fonts/IBMPlexMono-*.woff2` | `@fontsource/ibm-plex-mono@5.3.2` (latin, 400 y 700) | OFL 1.1 |
| `fonts/GeistMono-*.woff2` | `@fontsource/geist-mono@5.3.1` (latin, 400 y 700) | OFL 1.1 |
| `fonts/UbuntuMono-*.woff2` | `@fontsource/ubuntu-mono@5.3.1` (latin, 400 y 700) | Ubuntu Font Licence 1.0 |
| `fonts/VictorMono-*.woff2` | `@fontsource/victor-mono@5.3.1` (latin, 400 y 700) | OFL 1.1 |
| `fonts/RobotoMono-*.woff2` | `@fontsource/roboto-mono@5.3.1` (latin, 400 y 700) | OFL 1.1 |
| `fonts/Inconsolata-*.woff2` | `@fontsource/inconsolata@5.3.1` (latin, 400 y 700) | OFL 1.1 |
| `fonts/CommitMono-*.woff2` | `@fontsource/commit-mono@5.3.1` (latin, 400 y 700) | OFL 1.1 |
| `fonts/MapleMono-*.woff2` | `@fontsource/maple-mono@5.3.1` (latin, 400 y 700) | OFL 1.1 |
