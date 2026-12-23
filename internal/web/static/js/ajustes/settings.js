// Ajustes: una ventana con navegación lateral y una sección por tema (en vez de una lista larga con
// botones que abrían otras ventanas). Cada control guarda al cambiar; solo los paneles con campos de
// texto (avisos, remoto) tienen botón Guardar. Usa h, S, api, saveSettings, THEMES, COLORS, FONTS, loadTermFont,
// TERM_PALETTES, lookFields, orchSettingsDialog, folderField y los paneles de remote.js: se resuelven al llamar.

const stCss = document.createElement('style');
stCss.textContent = `
.stwin{width:80vw;max-width:1500px;height:80vh;display:flex;flex-direction:column;background:var(--panel);border:1px solid var(--line);border-radius:12px;box-shadow:0 20px 60px rgba(0,0,0,.6);overflow:hidden}
.st-top{display:flex;align-items:center;gap:8px;padding:12px 16px;border-bottom:1px solid var(--line);font:700 14px var(--sans)}
.st-main{flex:1;display:flex;min-height:0}
.st-nav{width:190px;flex:none;padding:10px 8px;border-right:1px solid var(--line);display:flex;flex-direction:column;gap:2px;overflow:auto}
.st-nav button{display:flex;align-items:center;gap:10px;height:36px;padding:0 10px;border:0;border-radius:7px;background:none;color:var(--mute);font:600 13px var(--sans);cursor:pointer;text-align:left}
.st-nav button svg{width:16px;height:16px;flex:none;fill:none;stroke:currentColor;stroke-width:1.8;stroke-linecap:round;stroke-linejoin:round}
.st-nav button:hover{background:var(--hover);color:var(--fg)}
.st-nav button.on{background:var(--sel);color:var(--fg)}
.st-body{flex:1;overflow:auto;padding:20px 24px 28px;display:flex;flex-direction:column;gap:20px;user-select:text}
.st-body>*{flex:none}
.st-body h3{margin:0;font:700 17px var(--sans)}
.st-body .st-sub{margin:-14px 0 0;color:var(--mute);font:13px/1.45 var(--sans)}
.st-stack{display:flex;flex-direction:column;gap:14px}
.st-group{border:1px solid var(--line);border-radius:10px;background:var(--panel2);overflow:hidden}
.st-group>h4{margin:0;padding:9px 14px;font:700 11px var(--sans);letter-spacing:.06em;text-transform:uppercase;color:var(--mute);border-bottom:1px solid var(--line)}
.st-row{display:flex;align-items:center;gap:16px;padding:11px 14px;min-height:46px}
.st-row+.st-row{border-top:1px solid var(--line)}
.st-row .tx{flex:1;min-width:0}
.st-row .tx b{display:block;font:600 13px var(--sans)}
.st-row .tx small{display:block;margin-top:2px;color:var(--mute);font:12px/1.4 var(--sans)}
.st-row .ctl{flex:none;display:flex;align-items:center;gap:8px;max-width:55%}
.st-row .ctl input[type=text],.st-row .ctl input:not([type]),.st-row .ctl select{min-width:200px}
.st-row.col{flex-direction:column;align-items:stretch;gap:8px}
.st-row.col .ctl{max-width:none}
.st-group>p,.st-group>.st-hint{margin:0;padding:10px 14px}
.st-hint{color:var(--mute);font:12.5px/1.5 var(--sans);margin:0}
.st-ok{color:var(--ok);font:600 12.5px var(--sans)}.st-warn{color:var(--warn);font:600 12.5px var(--sans)}.st-err{color:var(--bad);font:600 12.5px var(--sans);margin:0}
.st-actions{display:flex;gap:8px;flex-wrap:wrap}
.st-qrrow{display:flex;gap:18px;flex-wrap:wrap;align-items:flex-start}
.st-qr{background:#fff;padding:8px;border-radius:8px;line-height:0}
.swt{position:relative;width:38px;height:22px;flex:none;border:0;border-radius:11px;background:var(--line);cursor:pointer;transition:background .15s;padding:0}
.swt::after{content:"";position:absolute;top:3px;left:3px;width:16px;height:16px;border-radius:50%;background:#fff;transition:transform .15s}
.swt[aria-checked=true]{background:var(--accent)}.swt[aria-checked=true]::after{transform:translateX(16px)}
.swt:focus-visible,.st-nav button:focus-visible{outline:2px solid var(--accent);outline-offset:2px}
.st-themes{display:grid;grid-template-columns:repeat(4,1fr);gap:10px}
.st-theme{border:2px solid var(--line);border-radius:10px;padding:0;background:none;cursor:pointer;overflow:hidden;font:600 12px var(--sans);color:var(--fg)}
.st-theme.on{border-color:var(--accent)}
.st-theme .pv{height:54px;display:flex;flex-direction:column;gap:4px;padding:8px}
.st-theme .pv i{display:block;height:6px;border-radius:3px}
.st-theme span{display:block;padding:6px 8px;background:var(--panel2);text-align:left}
.st-swatches{display:flex;gap:8px;flex-wrap:wrap}
.st-swatch{width:26px;height:26px;border-radius:50%;border:2px solid transparent;cursor:pointer;padding:0;outline:1px solid var(--line)}
.st-swatch.on{border-color:var(--fg)}
.st-term{display:grid;grid-template-columns:repeat(auto-fill,minmax(150px,1fr));gap:8px}
.st-tp{border:2px solid var(--line);border-radius:8px;padding:8px 10px;cursor:pointer;font:600 11.5px var(--mono);text-align:left;line-height:1.5}
.st-tp.on{border-color:var(--accent)}
.st-tp small{display:block;font:600 11px var(--sans);opacity:.8;margin-top:3px}
.seg2{display:inline-flex;border:1px solid var(--line);border-radius:8px;overflow:hidden}
.seg2 button{height:28px;padding:0 12px;border:0;background:none;color:var(--mute);font:600 12px var(--sans);cursor:pointer}
.seg2 button+button{border-left:1px solid var(--line)}
.seg2 button.on{background:var(--sel);color:var(--fg)}
.osplit{display:flex;border:1px solid var(--line);border-radius:10px;background:var(--panel2);min-height:340px;overflow:hidden}
.olist{width:240px;flex:none;border-right:1px solid var(--line);display:flex;flex-direction:column;padding:6px;gap:2px;overflow:auto;max-height:calc(80vh - 330px)}
.oitem{display:flex;justify-content:space-between;align-items:center;gap:8px;padding:8px 10px;border:0;border-radius:7px;background:none;color:var(--fg);cursor:pointer;text-align:left;font:13px var(--sans)}
.oitem b{font-weight:600;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.oitem span{font:600 10.5px var(--mono);color:var(--mute);flex:none}
.oitem:hover{background:var(--hover)}.oitem.on{background:var(--sel)}
.oadd{margin-top:4px;padding:8px 10px;border:1px dashed var(--line);border-radius:7px;background:none;color:var(--accent);cursor:pointer;font:600 12.5px var(--sans);text-align:left}
.odetail{flex:1;min-width:0;padding:14px 16px;display:flex;flex-direction:column;gap:14px;overflow:auto;max-height:calc(80vh - 330px)}
.ofield{display:flex;flex-direction:column;gap:5px}
.ofield label{font:700 12px var(--sans);color:var(--fg)}
.ofield small{color:var(--mute);font:12px/1.4 var(--sans)}
.ofield textarea{font:12.5px/1.5 var(--mono);resize:vertical}
.ogrid{display:grid;grid-template-columns:repeat(auto-fit,minmax(190px,1fr));gap:14px}
.inl{display:inline-flex;align-items:center;gap:6px;color:var(--mute);font:12px var(--sans)}.inl input{width:90px}
.btn.danger{color:var(--bad);border-color:var(--bad);background:none}
.st-foot{position:sticky;bottom:-28px;margin:0 -24px -28px;padding:12px 24px;display:flex;align-items:center;gap:10px;background:var(--panel);border-top:1px solid var(--line);font:600 12.5px var(--sans);color:var(--mute)}
.st-foot.dirty{color:var(--warn)}
.primary[disabled]{opacity:.45;cursor:default}
.st-themegroup{margin:2px 0 -4px;font:700 11px var(--sans);letter-spacing:.06em;text-transform:uppercase;color:var(--mute)}
@media (max-width:900px){.stwin{width:96vw;height:92vh}}
@media (max-width:640px){.st-nav{width:56px}.st-nav button span{display:none}.st-themes{grid-template-columns:repeat(2,1fr)}.st-row{flex-wrap:wrap}.st-row .ctl{max-width:none}}
`;
document.head.append(stCss);

// ---- ayudantes de interfaz
const stGroup = (title, ...kids) => h('section', { class: 'st-group' }, title ? h('h4', {}, title) : null, ...kids);
const stRow = (title, hint, control, col) => h('div', { class: 'st-row' + (col ? ' col' : '') },
  h('div', { class: 'tx' }, h('b', {}, title), hint ? h('small', {}, hint) : null), control ? h('div', { class: 'ctl' }, control) : null);
function stSwitch(on, onchange) {
  const b = h('button', { class: 'swt', role: 'switch', 'aria-checked': String(!!on), type: 'button' });
  b.addEventListener('click', () => { const v = b.getAttribute('aria-checked') !== 'true'; b.setAttribute('aria-checked', String(v)); onchange(v); });
  return b;
}
function stSeg(options, cur, onpick) {
  const box = h('div', { class: 'seg2' });
  const paint = v => box.replaceChildren(...options.map(([val, label]) => h('button', { class: val === v ? 'on' : '', type: 'button', onclick: () => { onpick(val); paint(val); } }, label)));
  paint(cur);
  return box;
}
function stSelect(options, cur, onpick) {
  const sel = h('select', {}, options.map(([v, l]) => h('option', { value: String(v), selected: String(v) === String(cur) }, l)));
  sel.addEventListener('change', () => onpick(sel.value));
  return sel;
}
// live=false aplica el valor al soltar: lo usa el zoom, que cambia el tamaño del propio control y lo haría saltar bajo el dedo.
function stSlider(min, max, step, cur, unit, onpick, live = true) {
  const out = h('span', { class: 'muted', style: { font: '600 12px var(--mono)', minWidth: '46px', textAlign: 'right' } }, cur + unit);
  const r = h('input', { type: 'range', min: String(min), max: String(max), step: String(step), value: String(cur), style: { width: '180px', padding: '0' } });
  r.addEventListener('input', () => { out.textContent = r.value + unit; if (live) onpick(+r.value); });
  if (!live) r.addEventListener('change', () => onpick(+r.value));
  return h('span', { style: { display: 'inline-flex', alignItems: 'center', gap: '8px' } }, r, out);
}

// ---- secciones
const ST_ICONS = {
  look: '<circle cx="12" cy="12" r="9"/><path d="M12 3v18M12 3a9 9 0 0 1 0 18"/>',
  term: '<path d="M4 5h16v14H4zM7 10l3 2-3 2M12 15h4"/>',
  sess: '<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>',
  orch: '<circle cx="12" cy="5" r="2"/><circle cx="5" cy="19" r="2"/><circle cx="19" cy="19" r="2"/><path d="M12 7v4M12 11l-6 6M12 11l6 6"/>',
  mic: '<rect x="9" y="3" width="6" height="11" rx="3"/><path d="M5 11a7 7 0 0 0 14 0M12 18v3"/>',
  bell: '<path d="M6 16V11a6 6 0 0 1 12 0v5l2 2H4zM10 21h4"/>',
  phone: '<rect x="7" y="2" width="10" height="20" rx="2"/><path d="M11 18h2"/>',
  sys: '<circle cx="12" cy="12" r="3"/><path d="M12 2v3M12 19v3M2 12h3M19 12h3M5 5l2 2M17 17l2 2M19 5l-2 2M7 17l-2 2"/>',
};

function stLook() {
  const st = () => S.settings;
  const repaint = () => { const b = document.querySelector('.st-body'); if (b) { const y = b.scrollTop; b.replaceChildren(...stLook()); b.scrollTop = y; } };
  const set = p => { saveSettings(p); repaint(); };
  const card = k => { const t = THEMES[k]; return h('button', { class: 'st-theme' + (st().theme === k ? ' on' : ''), type: 'button', onclick: () => set({ theme: k }) },
    h('div', { class: 'pv', style: { background: t.v['--bg'] } }, h('i', { style: { background: t.v['--panel2'], width: '60%' } }), h('i', { style: { background: t.v['--mute'], width: '85%', opacity: '.5' } }), h('i', { style: { background: st().accent || t.v['--accent'], width: '35%' } })),
    h('span', {}, t.label)); };
  const themes = h('div', { class: 'st-stack' }, THEME_GROUPS.map(([title, keys]) => h('div', { class: 'st-stack', style: { gap: '8px' } }, h('div', { class: 'st-themegroup' }, title), h('div', { class: 'st-themes' }, keys.filter(k => THEMES[k]).map(card)))));
  const swatches = h('div', { class: 'st-swatches' },
    h('button', { class: 'chip' + (!st().accent ? ' on' : ''), type: 'button', onclick: () => set({ accent: '' }) }, 'Del tema'),
    ...COLORS.map(c => h('button', { class: 'st-swatch' + (st().accent === c ? ' on' : ''), type: 'button', title: c, 'aria-label': 'Acento ' + c, style: { background: c }, onclick: () => set({ accent: c }) })));
  const calm = stSwitch(!!st().reducedMotion, v => saveSettings({ reducedMotion: v }));
  return [
    h('h3', {}, 'Apariencia'),
    h('p', { class: 'st-sub' }, 'Cómo se ve la aplicación. Los cambios se aplican al instante.'),
    stGroup('Tema', h('div', { class: 'st-row col' }, themes)),
    stGroup('Detalles',
      stRow('Color de acento', 'Selección, botones y foco.', swatches, true),
      stRow('Estilo visual', 'Plano y con esquinas chicas, o con relieve.', stSeg([['normal', 'Normal'], ['clean', 'Limpio']], st().visualStyle || 'normal', v => saveSettings({ visualStyle: v }))),
      stRow('Zoom de la interfaz', 'Escala toda la ventana. No cambia la letra de la terminal (eso está en Terminal).', stSlider(80, 150, 5, st().uiZoom || 100, ' %', v => saveSettings({ uiZoom: +v }), false)),
      stRow('Reducir el movimiento', 'Sin animaciones ni transiciones.', calm)),
    h('div', {}, h('button', { class: 'btn', onclick: () => { saveSettings({ theme: 'dark', accent: '', uiZoom: 100, reducedMotion: false, visualStyle: 'normal' }); repaint(); } }, 'Restablecer apariencia')),
  ];
}

function stTerminal() {
  const st = () => S.settings;
  const repaint = () => { const b = document.querySelector('.st-body'); if (b) { const y = b.scrollTop; b.replaceChildren(...stTerminal()); b.scrollTop = y; } };
  const pal = (k, label, t) => h('button', { class: 'st-tp' + ((st().termTheme || '') === k ? ' on' : ''), type: 'button', style: { background: t.background, color: t.foreground }, onclick: () => { saveSettings({ termTheme: k }); repaint(); } },
    h('span', { style: { color: t.green } }, '$ '), 'claude', h('br'), h('span', { style: { color: t.red } }, '■ '), h('span', { style: { color: t.yellow } }, '■ '), h('span', { style: { color: t.blue } }, '■'),
    h('small', {}, label));
  const themeT = (THEMES[st().theme] || THEMES.dark).term;
  return [
    h('h3', {}, 'Terminal'),
    h('p', { class: 'st-sub' }, 'Letra, cursor y colores de las terminales.'),
    stGroup('Letra',
      stRow('Fuente', '', stSelect(Object.entries(FONTS).map(([k, [l]]) => [k, l]), st().fontFamily, v => loadTermFont(v).then(() => saveSettings({ fontFamily: v })))),
      stRow('Tamaño', '', stSlider(10, 22, 1, st().fontSize, ' px', v => saveSettings({ fontSize: +v })))),
    stGroup('Cursor',
      stRow('Forma', '', stSeg([['block', 'Bloque'], ['bar', 'Barra'], ['underline', 'Subrayado']], st().cursorStyle, v => saveSettings({ cursorStyle: v }))),
      stRow('Parpadeo', '', stSwitch(!!st().cursorBlink, v => saveSettings({ cursorBlink: v })))),
    stGroup('Historial',
      stRow('Líneas que recuerda cada terminal', 'Más líneas, más memoria.', stSelect([2000, 8000, 20000, 50000].map(n => [n, n.toLocaleString('es-AR')]), st().scrollback, v => saveSettings({ scrollback: +v })))),
    stGroup('Rendimiento',
      stRow('Aceleración por GPU (WebGL)', 'Dibuja las terminales con la tarjeta gráfica. Apagala si la pantalla se traba cada tanto: se ven igual, usan más CPU.', stSwitch(!st().noWebgl, v => saveSettings({ noWebgl: !v })))),
    stGroup('Colores de la terminal', h('div', { class: 'st-row col' }, h('div', { class: 'st-term' },
      pal('', 'Los del tema', themeT), ...Object.entries(TERM_PALETTES).map(([k, p]) => pal(k, p.label, p.t))))),
  ];
}

function stSessions() {
  const folder = folderField(S.settings.defaultCwd || '');
  const saveFolder = async () => {
    try { const r = await api('PUT', '/api/settings', { defaultCwd: folder.input.value.trim() }); S.settings.defaultCwd = r.defaultCwd; toast(r.defaultCwd ? 'Carpeta por defecto guardada' : 'Sin carpeta por defecto', 'var(--ok)'); } catch (e) { fail(e); }
  };
  return [
    h('h3', {}, 'Sesiones'),
    h('p', { class: 'st-sub' }, 'Cómo se ven y cómo arranca una sesión nueva.'),
    // Antes era un selector fijo en la barra de arriba; se usa poco y la barra quedaba cargada.
    stGroup('Vista',
      stRow('Sesiones del workspace', 'Pestañas: una sesión a la vez. Grilla: todas a la vista, lado a lado.',
        stSeg([['tabs', 'Pestañas'], ['grid', 'Grilla']], S.view, v => { S.view = v; pref.set('view', v); render(); }))),
    stGroup('Carpeta por defecto',
      h('p', { class: 'st-hint' }, 'Con esta carpeta arranca siempre "Nueva sesión". Vacío: usa la de la sesión actual.'),
      h('div', { class: 'st-row col' }, folder.input, folder.dirs,
        h('div', { class: 'st-actions' }, h('button', { class: 'primary', onclick: saveFolder }, 'Guardar carpeta'), h('button', { class: 'btn', onclick: () => { folder.input.value = ''; saveFolder(); } }, 'Quitar')))),
  ];
}

function stOrch() {
  return [
    h('h3', {}, 'Orquestación'),
    h('p', { class: 'st-sub' }, 'Un orquestador reparte el trabajo entre workers. Un rol define qué puede hacer cada uno, con qué modelo y bajo qué reglas.'),
    orchPanel(),
  ];
}

const ST_SECTIONS = [
  ['look', 'Apariencia', 'look', stLook],
  ['term', 'Terminal', 'term', stTerminal],
  ['sess', 'Sesiones', 'sess', stSessions],
  ['orch', 'Orquestación', 'orch', stOrch],
  ['jira', 'Cuentas de Jira', 'sess', () => [h('h3', {}, 'Cuentas de Jira'), h('p', { class: 'st-sub' }, 'Una por empresa. Con ellas ves tus tarjetas en el panel de Jira, arriba a la izquierda. Solo lectura: no se cambia nada en Jira.'), jiraPanel()]],
  ['prrev', 'Revisores de PRs', 'orch', () => [h('h3', {}, 'Revisores de PRs'), h('p', { class: 'st-sub' }, 'Agentes que revisan pull requests desde la pestaña Pull requests («Revisar con…»). Cada uno es una sesión de Claude con su rol, su skill y su cuenta. Proponen: publicar en GitHub siempre pasa por vos.'), pbReviewersPanel()]],
  ['voz', 'Voz', 'mic', () => stVoz()], // voz.js carga después: se resuelve al abrir
  ['alerts', 'Avisos', 'bell', () => [h('h3', {}, 'Avisos'), h('p', { class: 'st-sub' }, 'Te avisa cuando una sesión termina o te necesita, en la PC y en el celular.'), alertsPanel()]],
  ['remote', 'Celular y remoto', 'phone', () => [h('h3', {}, 'Celular y acceso remoto'), h('p', { class: 'st-sub' }, 'Usar esta PC desde el celular u otra máquina, por Tailscale.'), remotePanel()]],
  ['pcs', 'Otras PCs', 'phone', () => [h('h3', {}, 'Otras PCs'), h('p', { class: 'st-sub' }, 'Abrí la interfaz completa del Claude Manager de otra máquina en una ventana aparte. Las sesiones corren allá; esta PC solo las muestra.'), otrasPCsPanel()]],
  ['system', 'Sistema', 'sys', () => [h('h3', {}, 'Sistema'), h('p', { class: 'st-sub' }, 'Arranque y reinicio del servidor.'), systemPanel()]],
];

function settingsDialog(start) {
  document.querySelector('.st-veil')?.remove();
  let cur = start || pref.get('stsec', 'look');
  const body = h('div', { class: 'st-body' });
  const nav = h('nav', { class: 'st-nav' });
  const paint = () => {
    nav.replaceChildren(...ST_SECTIONS.map(([id, label, ic]) => {
      const b = h('button', { class: id === cur ? 'on' : '', type: 'button', onclick: () => { cur = id; try { pref.set('stsec', id); } catch {} paint(); } }, icon(ST_ICONS[ic]), h('span', {}, label));
      return b;
    }));
    body.replaceChildren(...ST_SECTIONS.find(s => s[0] === cur)[3]());
    body.scrollTop = 0;
  };
  const veil = h('div', { class: 'veil st-veil' },
    h('div', { class: 'stwin', role: 'dialog', 'aria-label': 'Ajustes' },
      h('div', { class: 'st-top' }, h('span', { class: 'grow' }, 'Ajustes'), h('button', { class: 'ib', title: 'Cerrar (Esc)', onclick: () => veil.remove() }, '✕')),
      h('div', { class: 'st-main' }, nav, body)));
  veil._cancel = () => veil.remove();
  closeOnBackdrop(veil, () => veil.remove());
  paint();
  document.body.append(veil);
}
