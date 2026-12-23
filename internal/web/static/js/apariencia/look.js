// Apariencia extra: zoom de la interfaz, movimiento reducido, estilo limpio y paleta de la terminal.
// Se carga antes del script principal; usa h, S y saveSettings en tiempo de llamada.

const TERM_PALETTES = {
  dracula: { label: 'Dracula', t: { background: '#282a36', foreground: '#f8f8f2', cursor: '#f8f8f2', selectionBackground: '#44475a', black: '#21222c', red: '#ff5555', green: '#50fa7b', yellow: '#f1fa8c', blue: '#bd93f9', magenta: '#ff79c6', cyan: '#8be9fd', white: '#f8f8f2', brightBlack: '#6272a4', brightRed: '#ff6e6e', brightGreen: '#69ff94', brightYellow: '#ffffa5', brightBlue: '#d6acff', brightMagenta: '#ff92df', brightCyan: '#a4ffff', brightWhite: '#ffffff' } },
  solarized: { label: 'Solarized oscuro', t: { background: '#002b36', foreground: '#839496', cursor: '#93a1a1', selectionBackground: '#073642', black: '#073642', red: '#dc322f', green: '#859900', yellow: '#b58900', blue: '#268bd2', magenta: '#d33682', cyan: '#2aa198', white: '#eee8d5', brightBlack: '#586e75', brightRed: '#cb4b16', brightGreen: '#586e75', brightYellow: '#657b83', brightBlue: '#839496', brightMagenta: '#6c71c4', brightCyan: '#93a1a1', brightWhite: '#fdf6e3' } },
  gruvbox: { label: 'Gruvbox', t: { background: '#282828', foreground: '#ebdbb2', cursor: '#ebdbb2', selectionBackground: '#504945', black: '#282828', red: '#cc241d', green: '#98971a', yellow: '#d79921', blue: '#458588', magenta: '#b16286', cyan: '#689d6a', white: '#a89984', brightBlack: '#928374', brightRed: '#fb4934', brightGreen: '#b8bb26', brightYellow: '#fabd2f', brightBlue: '#83a598', brightMagenta: '#d3869b', brightCyan: '#8ec07c', brightWhite: '#ebdbb2' } },
  nord: { label: 'Nord', t: { background: '#2e3440', foreground: '#d8dee9', cursor: '#d8dee9', selectionBackground: '#434c5e', black: '#3b4252', red: '#bf616a', green: '#a3be8c', yellow: '#ebcb8b', blue: '#81a1c1', magenta: '#b48ead', cyan: '#88c0d0', white: '#e5e9f0', brightBlack: '#4c566a', brightRed: '#bf616a', brightGreen: '#a3be8c', brightYellow: '#ebcb8b', brightBlue: '#81a1c1', brightMagenta: '#b48ead', brightCyan: '#8fbcbb', brightWhite: '#eceff4' } },
  tokyo: { label: 'Tokyo Night', t: { background: '#1a1b26', foreground: '#c0caf5', cursor: '#c0caf5', selectionBackground: '#33467c', black: '#15161e', red: '#f7768e', green: '#9ece6a', yellow: '#e0af68', blue: '#7aa2f7', magenta: '#bb9af7', cyan: '#7dcfff', white: '#a9b1d6', brightBlack: '#414868', brightRed: '#f7768e', brightGreen: '#9ece6a', brightYellow: '#e0af68', brightBlue: '#7aa2f7', brightMagenta: '#bb9af7', brightCyan: '#7dcfff', brightWhite: '#c0caf5' } },
  catppuccin: { label: 'Catppuccin Mocha', t: { background: '#1e1e2e', foreground: '#cdd6f4', cursor: '#f5e0dc', selectionBackground: '#585b70', black: '#45475a', red: '#f38ba8', green: '#a6e3a1', yellow: '#f9e2af', blue: '#89b4fa', magenta: '#f5c2e7', cyan: '#94e2d5', white: '#bac2de', brightBlack: '#585b70', brightRed: '#f38ba8', brightGreen: '#a6e3a1', brightYellow: '#f9e2af', brightBlue: '#89b4fa', brightMagenta: '#f5c2e7', brightCyan: '#94e2d5', brightWhite: '#a6adc8' } },
  rosepine: { label: 'Rosé Pine', t: { background: '#191724', foreground: '#e0def4', cursor: '#e0def4', selectionBackground: '#403d52', black: '#26233a', red: '#eb6f92', green: '#31748f', yellow: '#f6c177', blue: '#9ccfd8', magenta: '#c4a7e7', cyan: '#ebbcba', white: '#e0def4', brightBlack: '#6e6a86', brightRed: '#eb6f92', brightGreen: '#31748f', brightYellow: '#f6c177', brightBlue: '#9ccfd8', brightMagenta: '#c4a7e7', brightCyan: '#ebbcba', brightWhite: '#e0def4' } },
  onedark: { label: 'One Dark', t: { background: '#282c34', foreground: '#abb2bf', cursor: '#528bff', selectionBackground: '#3e4451', black: '#282c34', red: '#e06c75', green: '#98c379', yellow: '#e5c07b', blue: '#61afef', magenta: '#c678dd', cyan: '#56b6c2', white: '#abb2bf', brightBlack: '#5c6370', brightRed: '#e06c75', brightGreen: '#98c379', brightYellow: '#e5c07b', brightBlue: '#61afef', brightMagenta: '#c678dd', brightCyan: '#56b6c2', brightWhite: '#ffffff' } },
  everforest: { label: 'Everforest', t: { background: '#2d353b', foreground: '#d3c6aa', cursor: '#d3c6aa', selectionBackground: '#475258', black: '#475258', red: '#e67e80', green: '#a7c080', yellow: '#dbbc7f', blue: '#7fbbb3', magenta: '#d699b6', cyan: '#83c092', white: '#d3c6aa', brightBlack: '#859289', brightRed: '#e67e80', brightGreen: '#a7c080', brightYellow: '#dbbc7f', brightBlue: '#7fbbb3', brightMagenta: '#d699b6', brightCyan: '#83c092', brightWhite: '#f2efdf' } },
  ayu: { label: 'Ayu Mirage', t: { background: '#1f2430', foreground: '#cccac2', cursor: '#ffcc66', selectionBackground: '#33415e', black: '#171b24', red: '#ed8274', green: '#87d96c', yellow: '#facc6e', blue: '#6dcbfa', magenta: '#dfbfff', cyan: '#90e1c6', white: '#c7c7c7', brightBlack: '#686868', brightRed: '#f28779', brightGreen: '#d5ff80', brightYellow: '#ffd173', brightBlue: '#73d0ff', brightMagenta: '#dfbfff', brightCyan: '#95e6cb', brightWhite: '#ffffff' } },
  monokai: { label: 'Monokai', t: { background: '#272822', foreground: '#f8f8f2', cursor: '#f8f8f0', selectionBackground: '#49483e', black: '#272822', red: '#f92672', green: '#a6e22e', yellow: '#f4bf75', blue: '#66d9ef', magenta: '#ae81ff', cyan: '#a1efe4', white: '#f8f8f2', brightBlack: '#75715e', brightRed: '#f92672', brightGreen: '#a6e22e', brightYellow: '#f4bf75', brightBlue: '#66d9ef', brightMagenta: '#ae81ff', brightCyan: '#a1efe4', brightWhite: '#f9f8f5' } },
  solarizedlight: { label: 'Solarized claro', t: { background: '#fdf6e3', foreground: '#657b83', cursor: '#586e75', selectionBackground: '#eee8d5', black: '#073642', red: '#dc322f', green: '#859900', yellow: '#b58900', blue: '#268bd2', magenta: '#d33682', cyan: '#2aa198', white: '#eee8d5', brightBlack: '#002b36', brightRed: '#cb4b16', brightGreen: '#586e75', brightYellow: '#657b83', brightBlue: '#839496', brightMagenta: '#6c71c4', brightCyan: '#93a1a1', brightWhite: '#fdf6e3' } },
  latte: { label: 'Catppuccin Latte', t: { background: '#eff1f5', foreground: '#4c4f69', cursor: '#dc8a78', selectionBackground: '#acb0be', black: '#5c5f77', red: '#d20f39', green: '#40a02b', yellow: '#df8e1d', blue: '#1e66f5', magenta: '#ea76cb', cyan: '#179299', white: '#acb0be', brightBlack: '#6c6f85', brightRed: '#d20f39', brightGreen: '#40a02b', brightYellow: '#df8e1d', brightBlue: '#1e66f5', brightMagenta: '#ea76cb', brightCyan: '#179299', brightWhite: '#bcc0cc' } },
  gruvlight: { label: 'Gruvbox claro', t: { background: '#fbf1c7', foreground: '#3c3836', cursor: '#3c3836', selectionBackground: '#d5c4a1', black: '#282828', red: '#cc241d', green: '#98971a', yellow: '#d79921', blue: '#458588', magenta: '#b16286', cyan: '#689d6a', white: '#7c6f64', brightBlack: '#928374', brightRed: '#9d0006', brightGreen: '#79740e', brightYellow: '#b57614', brightBlue: '#076678', brightMagenta: '#8f3f71', brightCyan: '#427b58', brightWhite: '#3c3836' } },
  githublight: { label: 'GitHub claro', t: { background: '#ffffff', foreground: '#24292f', cursor: '#24292f', selectionBackground: '#bcd4ff', black: '#24292f', red: '#cf222e', green: '#116329', yellow: '#9a6700', blue: '#0969da', magenta: '#8250df', cyan: '#1b7c83', white: '#6e7781', brightBlack: '#57606a', brightRed: '#a40e26', brightGreen: '#1a7f37', brightYellow: '#bf8700', brightBlue: '#218bff', brightMagenta: '#a475f9', brightCyan: '#3192aa', brightWhite: '#8c959f' } },
  mono: { label: 'Monocromo', t: { background: '#0d0d0d', foreground: '#d0d0d0', cursor: '#d0d0d0', selectionBackground: '#3a3a3a', black: '#0d0d0d', red: '#d0d0d0', green: '#d0d0d0', yellow: '#d0d0d0', blue: '#d0d0d0', magenta: '#d0d0d0', cyan: '#d0d0d0', white: '#d0d0d0', brightBlack: '#707070', brightRed: '#ffffff', brightGreen: '#ffffff', brightYellow: '#ffffff', brightBlue: '#ffffff', brightMagenta: '#ffffff', brightCyan: '#ffffff', brightWhite: '#ffffff' } },
};
// Temas de la interfaz derivados de una paleta corta: de pocos colores salen los 14 que usa la interfaz.
// El color de la terminal sale de TERM_PALETTES (la misma clave), así tema y terminal combinan.
const hexRgb = h => [1, 3, 5].map(i => parseInt(h.slice(i, i + 2), 16));
const mixHex = (a, b, t) => '#' + hexRgb(a).map((v, i) => Math.round(v * (1 - t) + hexRgb(b)[i] * t).toString(16).padStart(2, '0')).join('');
function mkTheme(key, label, c) {
  const lum = hx => { const [r, g, b] = hexRgb(hx).map(v => v / 255).map(v => v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4); return 0.2126 * r + 0.7152 * g + 0.0722 * b; };
  const t = TERM_PALETTES[key]?.t;
  return { label, v: { '--bg': c.bg, '--panel': c.panel, '--panel2': c.panel2, '--line': c.line, '--fg': c.fg, '--mute': c.mute, '--dim': mixHex(c.mute, c.bg, 0.45),
    '--accent': c.accent, '--hover': mixHex(c.panel2, c.fg, 0.06), '--sel': mixHex(c.bg, c.accent, 0.22), '--term-bg': t?.background || c.panel,
    '--menu-bg': c.panel2, '--menu-line': mixHex(c.line, c.fg, 0.1), '--on-accent': lum(c.accent) > 0.4 ? '#0b0e14' : '#ffffff' }, term: t };
}
const EXTRA_THEMES = {
  nord: mkTheme('nord', 'Nord', { bg: '#242933', panel: '#2e3440', panel2: '#3b4252', line: '#434c5e', fg: '#d8dee9', mute: '#8f9bb3', accent: '#88c0d0' }),
  dracula: mkTheme('dracula', 'Dracula', { bg: '#21222c', panel: '#282a36', panel2: '#343746', line: '#44475a', fg: '#f8f8f2', mute: '#9aa0c0', accent: '#bd93f9' }),
  tokyo: mkTheme('tokyo', 'Tokyo Night', { bg: '#16161e', panel: '#1a1b26', panel2: '#24283b', line: '#3b4261', fg: '#c0caf5', mute: '#7982a9', accent: '#7aa2f7' }),
  catppuccin: mkTheme('catppuccin', 'Catppuccin', { bg: '#181825', panel: '#1e1e2e', panel2: '#313244', line: '#45475a', fg: '#cdd6f4', mute: '#a6adc8', accent: '#cba6f7' }),
  rosepine: mkTheme('rosepine', 'Rosé Pine', { bg: '#14111f', panel: '#191724', panel2: '#26233a', line: '#403d52', fg: '#e0def4', mute: '#908caa', accent: '#ebbcba' }),
  onedark: mkTheme('onedark', 'One Dark', { bg: '#21252b', panel: '#282c34', panel2: '#2c313a', line: '#3e4451', fg: '#abb2bf', mute: '#7f848e', accent: '#61afef' }),
  gruvbox: mkTheme('gruvbox', 'Gruvbox', { bg: '#1d2021', panel: '#282828', panel2: '#32302f', line: '#504945', fg: '#ebdbb2', mute: '#a89984', accent: '#fabd2f' }),
  everforest: mkTheme('everforest', 'Everforest', { bg: '#272e33', panel: '#2d353b', panel2: '#343f44', line: '#475258', fg: '#d3c6aa', mute: '#859289', accent: '#a7c080' }),
  ayu: mkTheme('ayu', 'Ayu Mirage', { bg: '#191e2a', panel: '#1f2430', panel2: '#272d3b', line: '#33415e', fg: '#cccac2', mute: '#707a8c', accent: '#ffcc66' }),
  solarized: mkTheme('solarized', 'Solarized', { bg: '#00212b', panel: '#002b36', panel2: '#073642', line: '#124a58', fg: '#93a1a1', mute: '#6a8088', accent: '#2aa198' }),
  solarizedlight: mkTheme('solarizedlight', 'Solarized claro', { bg: '#f5eed8', panel: '#fdf6e3', panel2: '#eee8d5', line: '#d9d2bc', fg: '#586e75', mute: '#7c9097', accent: '#268bd2' }),
  latte: mkTheme('latte', 'Catppuccin Latte', { bg: '#e6e9ef', panel: '#eff1f5', panel2: '#dce0e8', line: '#ccd0da', fg: '#4c4f69', mute: '#6c6f85', accent: '#8839ef' }),
  gruvlight: mkTheme('gruvlight', 'Gruvbox claro', { bg: '#f2e5bc', panel: '#fbf1c7', panel2: '#ebdbb2', line: '#d5c4a1', fg: '#3c3836', mute: '#7c6f64', accent: '#b57614' }),
};
// Cómo se agrupan en Ajustes (la clave "light" y las oscuras base viven en index.html).
const THEME_GROUPS = [
  ['Oscuros', ['dark', 'midnight', 'graphite', 'nord', 'dracula', 'tokyo', 'catppuccin', 'rosepine', 'onedark', 'gruvbox', 'everforest', 'ayu', 'solarized']],
  ['Claros', ['light', 'latte', 'solarizedlight', 'gruvlight']],
];
const termThemeFor = st => TERM_PALETTES[st.termTheme]?.t || null;

const lookStyle = document.createElement('style');
lookStyle.textContent = `
body.calm *,body.calm *::before,body.calm *::after{animation:none !important;transition:none !important}
body.clean .pane,body.clean .modal,body.clean .jn,body.clean .onode,body.clean .chip,body.clean .btn,body.clean .primary,body.clean .menu,body.clean input,body.clean textarea,body.clean select{border-radius:3px}
body.clean .modal,body.clean .menu{box-shadow:none}
body.clean .srow,body.clean .tab{border-radius:2px}
`;
document.head.append(lookStyle);

function lookApply(st) {
  const z = (st.uiZoom || 100) / 100;
  document.documentElement.style.zoom = z === 1 ? '' : String(z);
  document.body.classList.toggle('calm', !!st.reducedMotion);
  document.body.classList.toggle('clean', st.visualStyle === 'clean');
}

// Controles del diálogo de ajustes. Cada cambio se aplica y se guarda con saveSettings.
function lookFields() {
  const st = S.settings;
  const chip = (cur, val, label, pick) => h('button', { class: 'chip' + (cur === val ? ' on' : ''), onclick: () => { pick(val); paint(); } }, label);
  const dyn = h('div', { style: { display: 'flex', flexDirection: 'column', gap: '12px' } });
  const out = h('span', { class: 'muted', style: { font: '600 12px var(--mono)', minWidth: '40px' } }, (st.uiZoom || 100) + ' %');
  const zoom = h('input', { type: 'range', min: '70', max: '150', step: '5', value: String(st.uiZoom || 100), style: { flex: '1', padding: '0' } });
  zoom.addEventListener('input', () => { out.textContent = zoom.value + ' %'; saveSettings({ uiZoom: +zoom.value }); });
  const calm = h('input', { type: 'checkbox', checked: !!st.reducedMotion });
  calm.addEventListener('change', () => saveSettings({ reducedMotion: calm.checked }));
  const paint = () => dyn.replaceChildren(
    h('div', { class: 'field' }, h('label', {}, 'Estilo visual'), h('div', { class: 'chips' },
      chip(S.settings.visualStyle || 'normal', 'normal', 'Normal', v => saveSettings({ visualStyle: v })),
      chip(S.settings.visualStyle || 'normal', 'clean', 'Limpio (plano, esquinas chicas)', v => saveSettings({ visualStyle: v })))),
    h('div', { class: 'field' }, h('label', {}, 'Colores de la terminal'), h('div', { class: 'chips' },
      chip(S.settings.termTheme || '', '', 'Los del tema', v => saveSettings({ termTheme: v })),
      ...Object.entries(TERM_PALETTES).map(([k, p]) => chip(S.settings.termTheme || '', k, p.label, v => saveSettings({ termTheme: v }))))));
  paint();
  return [
    dyn,
    h('div', { class: 'field' }, h('label', {}, 'Zoom de la interfaz'), h('div', { style: { display: 'flex', gap: '10px', alignItems: 'center' } }, zoom, out)),
    h('label', { style: { display: 'flex', gap: '8px', alignItems: 'center', cursor: 'pointer' } }, calm, 'Reducir el movimiento (sin animaciones)'),
  ];
}
