'use strict';
// ------------------------------------------------------------------ ajustes y apariencia
const THEMES = {
  dark: { label: 'Oscuro', v: { '--bg': '#0f1115', '--panel': '#161922', '--panel2': '#1c2030', '--line': '#2a3042', '--fg': '#e4e7ee', '--mute': '#8b93a7', '--dim': '#5d6478', '--accent': '#7aa2f7', '--hover': '#222838', '--sel': '#26304a', '--term-bg': '#0c0e13', '--menu-bg': '#1a1e2b', '--menu-line': '#333b52', '--on-accent': '#0b0e14' },
    term: { background: '#0c0e13', foreground: '#e4e7ee', cursor: '#e4e7ee', selectionBackground: '#33456e' } },
  midnight: { label: 'Medianoche', v: { '--bg': '#0a0d17', '--panel': '#0f1424', '--panel2': '#141b30', '--line': '#222c4a', '--fg': '#dfe6ff', '--mute': '#8390b8', '--dim': '#56608a', '--accent': '#6ea8ff', '--hover': '#1a2340', '--sel': '#1f2d56', '--term-bg': '#070a13', '--menu-bg': '#121a30', '--menu-line': '#2b3862', '--on-accent': '#0b0e14' },
    term: { background: '#070a13', foreground: '#dfe6ff', cursor: '#dfe6ff', selectionBackground: '#2a3d78' } },
  graphite: { label: 'Grafito', v: { '--bg': '#141414', '--panel': '#1b1b1b', '--panel2': '#222222', '--line': '#333333', '--fg': '#e6e6e6', '--mute': '#9a9a9a', '--dim': '#666666', '--accent': '#e0a458', '--hover': '#2a2a2a', '--sel': '#33302a', '--term-bg': '#101010', '--menu-bg': '#202020', '--menu-line': '#3a3a3a', '--on-accent': '#0b0e14' },
    term: { background: '#101010', foreground: '#e6e6e6', cursor: '#e6e6e6', selectionBackground: '#4a4030' } },
  light: { label: 'Claro', v: { '--bg': '#f6f7f9', '--panel': '#ffffff', '--panel2': '#eef0f4', '--line': '#d9dde6', '--fg': '#1b2030', '--mute': '#5d667d', '--dim': '#8b93a7', '--accent': '#3b6ef6', '--hover': '#e8ebf2', '--sel': '#dfe6fb', '--term-bg': '#ffffff', '--menu-bg': '#ffffff', '--menu-line': '#cfd4df', '--on-accent': '#ffffff' },
    term: { background: '#ffffff', foreground: '#1b2030', cursor: '#1b2030', selectionBackground: '#bcd4ff', black: '#1b2030', red: '#c4262e', green: '#1a7f37', yellow: '#9a6700', blue: '#0b5bd3', magenta: '#8250df', cyan: '#0a7f8f', white: '#6e7781',
      brightBlack: '#57606a', brightRed: '#e5484d', brightGreen: '#2da44e', brightYellow: '#bf8700', brightBlue: '#218bff', brightMagenta: '#a475f9', brightCyan: '#1b9aaa', brightWhite: '#8c959f' } },
};
// Detrás de cada familia va la Meslo incluida: el navegador saca de ella cada símbolo que le falte (íconos Nerd Font, ⎿,
// cajas), así ninguna fuente rompe lo que dibuja claude. iA Writer Mono S (la de Omarchy) no viene con el Manager: se usa
// la instalada, y en una máquina sin ella la terminal queda igual que con Meslo.
const NERD = "'CPM Nerd Mono', monospace";
const FONTS = {
  meslo: ['Meslo Nerd Font', NERD],
  jetbrains: ['JetBrains Mono', `'JetBrains Mono', ${NERD}`],
  iawriter: ['iA Writer Mono S', `'iA Writer Mono S', ${NERD}`],
  cascadia: ['Cascadia Code', `'CPM Cascadia Code', ${NERD}`],
  fira: ['Fira Code', `'CPM Fira Code', ${NERD}`],
  hack: ['Hack', `'CPM Hack', ${NERD}`],
  sourcecode: ['Source Code Pro', `'CPM Source Code Pro', ${NERD}`],
  plex: ['IBM Plex Mono', `'CPM IBM Plex Mono', ${NERD}`],
  geist: ['Geist Mono', `'CPM Geist Mono', ${NERD}`],
  ubuntu: ['Ubuntu Mono', `'CPM Ubuntu Mono', ${NERD}`],
  victor: ['Victor Mono', `'CPM Victor Mono', ${NERD}`],
  roboto: ['Roboto Mono', `'CPM Roboto Mono', ${NERD}`],
  inconsolata: ['Inconsolata', `'CPM Inconsolata', ${NERD}`],
  commit: ['Commit Mono', `'CPM Commit Mono', ${NERD}`],
  maple: ['Maple Mono', `'CPM Maple Mono', ${NERD}`],
  system: ['Monospace del sistema', 'monospace'],
};

// xterm mide el ancho de la celda al aplicar la fuente: si el archivo todavía no bajó, mide con la de respaldo y las
// letras quedan corridas. Por eso la fuente se carga (normal y negrita) antes de aplicarla.
function loadTermFont(family) {
  const f = (FONTS[family] || FONTS.meslo)[1];
  return Promise.all([document.fonts.load(`13px ${f}`), document.fonts.load(`700 13px ${f}`)]).catch(() => {});
}
const luminance = hex => { const [r, g, b] = [1, 3, 5].map(i => parseInt(hex.slice(i, i + 2), 16) / 255).map(c => c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4); return 0.2126 * r + 0.7152 * g + 0.0722 * b; };

Object.assign(THEMES, EXTRA_THEMES);

function termOptions() {
  const st = S.settings;
  return { fontFamily: FONTS[st.fontFamily][1], fontSize: st.fontSize, scrollback: st.scrollback, cursorStyle: st.cursorStyle, cursorBlink: st.cursorBlink, theme: termThemeFor(st) || (THEMES[st.theme] || THEMES.dark).term };
}
function applySettings() {
  const st = S.settings, th = THEMES[st.theme] || THEMES.dark, root = document.documentElement.style;
  for (const [k, v] of Object.entries(th.v)) root.setProperty(k, v);
  if (st.accent) { root.setProperty('--accent', st.accent); root.setProperty('--on-accent', luminance(st.accent) > 0.5 ? '#0b0e14' : '#ffffff'); }
  lookApply(st);
  document.body.classList.toggle('light-ui', luminance(th.v['--bg']) > 0.5);
  const opts = termOptions();
  for (const t of T.values()) { Object.assign(t.term.options, opts); setWebgl(t, !st.noWebgl && !termHidden(t)); t.cols = 0; fitTerm(t); }
}

// Cada cambio se aplica al instante y se guarda en el server con una pausa de 350 ms (para no
// mandar un pedido por cada paso del control de tamaño).
let settingsPending = {}, settingsTimer;
function saveSettings(patch) {
  Object.assign(S.settings, patch);
  Object.assign(settingsPending, patch);
  applySettings();
  clearTimeout(settingsTimer);
  settingsTimer = setTimeout(() => { const body = settingsPending; settingsPending = {}; api('PUT', '/api/settings', body).catch(fail); }, 350);
}

// Selector de carpeta: escribir una ruta o navegar. Lo usan "nueva sesión" y los ajustes.
function folderField(value, onChange) {
  const input = h('input', { value, placeholder: '/ruta/a/la/carpeta', spellcheck: 'false' });
  const dirs = h('div', { class: 'dirs' });
  const pick = v => { input.value = v; browse(v); onChange?.(); };
  const browse = async p => {
    try {
      const d = await api('GET', '/api/dirs?path=' + encodeURIComponent(p || ''));
      // Crear la carpeta dentro de la que se está mirando; al crearla se entra en ella y queda elegida.
      const mk = h('div', { class: 'mk', onclick: async () => {
        const n = await ask('Nueva carpeta en ' + home(d.path), '', 'nombre de la carpeta');
        if (!n) return;
        try { const r = await api('POST', '/api/mkdir', { parent: d.path, name: n }); pick(r.path); } catch (e) { fail(e); }
      } }, '+ Nueva carpeta aquí');
      dirs.replaceChildren(mk,
        ...d.recent.slice(0, 6).map(r => h('div', { class: 'rc', onclick: () => pick(r) }, '★ ' + home(r))),
        h('div', { onclick: () => pick(d.parent) }, '↑ ' + home(d.parent)),
        ...d.dirs.map(n => h('div', { onclick: () => pick(d.path.replace(/\/$/, '') + '/' + n) }, '▸ ' + n)));
    } catch { /* carpeta escrita a mano que todavía no existe: queda la lista anterior */ }
  };
  let tmr;
  input.addEventListener('input', () => { clearTimeout(tmr); tmr = setTimeout(() => { browse(input.value); onChange?.(); }, 250); });
  browse(value);
  return { input, dirs };
}

const fmtTok = n => n >= 1e6 ? (n / 1e6) + 'M' : Math.round(n / 1e3) + 'K';
const EFFORT_TXT = { low: 'bajo', medium: 'medio', high: 'alto', xhigh: 'muy alto', max: 'máximo' };

async function newSessionDialog(pre = {}) {
  if (!S.profiles.length) { fail('No hay cuentas: falta el archivo de cuentas.'); return; }
  const cur = sessionById(S.sel);
  const st = { profile: pre.profile || cur?.profile || S.profiles[0].name, kind: pre.kind || 'claude', model: pre.model || '', effort: '', more: false, runtime: pref.get('runtime', ''), fullscreen: pref.get('fullscreen', false), mode: pref.get('newmode', '') };
  // La carpeta por defecto (Ajustes) manda; si no hay, la de la sesión que se está mirando.
  // Si la carpeta es un repo de git se ofrece abrir la sesión en un worktree nuevo (ver paintWt).
  let repoInfo = null, repoSeq = 0;
  const checkRepo = async () => {
    const seq = ++repoSeq, p = cwd.value.trim();
    let r = null;
    if (p) { try { r = await api('GET', '/api/repo?path=' + encodeURIComponent(p)); } catch { /* carpeta que todavía no existe */ } }
    if (seq !== repoSeq) return; // se cambió de carpeta mientras preguntaba
    repoInfo = r?.repo ? r : null;
    if (!repoInfo) wtBox.checked = false;
    paintWt();
  };
  // Si la carpeta ya tiene conversaciones de Claude (de cualquier cuenta) se avisa acá mismo, para retomar una sin abrir antes una
  // sesión vacía y buscarla en el historial.
  let histSeq = 0, histN = 0;
  const histNote = h('span', {}), histBtn = h('button', { class: 'btn', type: 'button', onclick: () => resumeFrom(cwd.value.trim()) }, 'Retomar…');
  const histRow = h('div', { class: 'fsrow', style: { display: 'none' } }, histNote, histBtn);
  const checkHist = async () => {
    const seq = ++histSeq, p = cwd.value.trim();
    let list = [];
    if (p) { try { list = await api('GET', '/api/m/chats?cwd=' + encodeURIComponent(p)); } catch { /* sin saberlo no se avisa */ } }
    if (seq !== histSeq) return; // se cambió de carpeta mientras preguntaba
    histN = list.length;
    histNote.textContent = histN === 1 ? 'Esta carpeta ya tiene una conversación de Claude.' : `Esta carpeta ya tiene ${histN} conversaciones de Claude.`;
    histRow.style.display = histN ? '' : 'none';
  };
  const folder = folderField(pre.cwd || S.settings.defaultCwd || cur?.cwd || '', () => { checkRepo(); checkHist(); });
  const cwd = folder.input;
  const name = h('input', { placeholder: 'Por defecto, el nombre de la carpeta' });
  const wtBox = h('input', { type: 'checkbox' }), wtNote = h('small', {});
  const wtRow = h('label', { class: 'fsrow', style: { display: 'none' }, title: 'Arma una carpeta y una rama nuevas del mismo repo para trabajar en dos cosas a la vez.' }, wtBox,
    h('span', {}, h('b', {}, 'Crear un worktree nuevo'), wtNote));
  const paintWt = () => {
    // Un orquestador arma sus propios worktrees: no se combina.
    wtRow.style.display = repoInfo && st.kind !== 'orq' ? '' : 'none';
    if (st.kind === 'orq') wtBox.checked = false;
    name.placeholder = wtBox.checked ? 'Obligatorio: es el nombre de la sesión y del worktree' : 'Por defecto, el nombre de la carpeta';
    wtNote.textContent = wtBox.checked ? `Sale del HEAD actual (${repoInfo?.branch || '?'}) y queda en ${base(repoInfo?.root || '')}-worktrees/${(name.value.trim() || 'nombre').toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '') || 'nombre'}-xxxxx` : 'Una carpeta y una rama propias de la sesión, para trabajar en dos cosas a la vez.';
  };
  wtBox.addEventListener('change', () => { paintWt(); if (wtBox.checked) name.focus(); });
  name.addEventListener('input', () => { if (wtBox.checked) paintWt(); });
  // Cuenta: un selector (con más cuentas los botones no entran). Tipo: tres opciones fijas, en un control segmentado.
  const accDot = h('i', { class: 'adot' }), accInfo = h('div', { class: 'minfo' });
  // Plan y correo de cada cuenta (los pregunta el servidor a claude); mientras llegan, el selector muestra solo el nombre.
  const authOf = {};
  const PLAN = { pro: 'Pro', max: 'Max', team: 'Team', enterprise: 'Enterprise', free: 'Free' };
  const accLabel = p => [p.label || p.name, p.default ? 'por defecto' : '', PLAN[authOf[p.name]?.plan] || authOf[p.name]?.plan || ''].filter(Boolean).join(' · ');
  const acc = h('select', {}), kind = h('div', { class: 'nseg' });
  acc.addEventListener('change', () => { st.profile = acc.value; paint(); });
  const wsSel = h('select', {}, S.workspaces.map(w => h('option', { value: w.id, selected: w.id === (pre.workspace || activeWs()) }, w.name)));
  const orq = orchFields(cwd);
  const root = h('div', { class: 'nsd' }); // se ensancha y pasa a dos columnas cuando el tipo es Orquestador

  // Modelos: los mismos que muestra /model para la cuenta elegida (catálogo que deja Claude Code en
  // la carpeta de la cuenta). Al cambiar de cuenta se vuelven a pedir.
  const modelBox = h('div', { class: 'models' });
  const modelOther = h('input', { placeholder: 'Nombre completo, ej. claude-opus-5-5', spellcheck: 'false' });
  const modelField = h('div', { class: 'field' }, h('label', {}, 'Modelo'), modelBox);
  // Perfil de arranque (portado de Alethe): cuánta personalización y concurrencia carga Claude.
  const RUNTIMES = [['', 'Completo', 'Claude arranca como siempre, con todo lo que tenga tu cuenta: MCP, plugins, skills y hooks.'],
    ['lean', 'Liviano', 'Menos herramientas en paralelo y los servidores MCP se conectan de a uno. Para cuando hay muchos MCP o plugins y el arranque se pone pesado.'],
    ['diagnostic', 'Diagnóstico', 'Arranca en modo seguro, sin plugins, skills, CLAUDE.md, hooks ni MCP, para saber si un fallo viene de la configuración. La app no recibe el estado ni retiene los permisos de esa sesión: se contestan en la terminal.']];
  const rtBox = h('select', { id: 'nsRuntime', onchange: () => { st.runtime = rtBox.value; pref.set('runtime', st.runtime); paintRuntime(); } }), rtNote = h('div', { class: 'minfo' });
  const rtField = h('div', { class: 'field' }, h('label', { for: 'nsRuntime' }, 'Arranque'), rtBox, rtNote);
  const paintRuntime = () => {
    if (st.kind === 'orq' && st.runtime === 'diagnostic') st.runtime = ''; // el orquestador necesita sus MCP
    rtBox.replaceChildren(...RUNTIMES.map(([v, l, tip]) => {
      const off = v === 'diagnostic' && st.kind === 'orq';
      return h('option', { value: v, selected: st.runtime === v, disabled: off ? true : null, title: off ? 'Un orquestador necesita sus MCP: el modo diagnóstico los desactiva.' : tip }, l);
    }));
    rtBox.value = st.runtime;
    rtNote.textContent = RUNTIMES.find(r => r[0] === st.runtime)?.[2] || '';
  };
  let catalog = null, loadedFor = null;
  const paintModels = () => {
    if (!catalog) { modelBox.replaceChildren(h('div', { class: 'muted' }, 'Cargando modelos de la cuenta…')); return; }
    const all = catalog.models;
    const now = all.find(m => m.value === catalog.current);
    const sel = all.find(m => m.value === st.model) || (st.model === '' ? now : null);
    const opt = (m, label) => h('option', { value: m.value, selected: m.value === st.model }, label || m.label);
    const main = all.filter(m => m.section !== 'overflow'), more = all.filter(m => m.section === 'overflow');
    const pick = h('select', {},
      h('option', { value: '', selected: st.model === '' }, 'Por defecto' + (now ? ` (hoy: ${now.label})` : '')),
      ...main.map(m => opt(m)),
      more.length ? h('optgroup', { label: 'Más modelos' }, ...more.map(m => opt(m))) : null,
      h('option', { value: '__other', selected: st.model === '__other' }, 'Otro…'));
    pick.addEventListener('change', () => {
      st.model = pick.value;
      const m = all.find(x => x.value === st.model) || (st.model === '' ? now : null);
      if (!(m?.efforts || []).includes(st.effort)) st.effort = '';
      paintModels();
      if (st.model === '__other') modelOther.focus();
    });
    const parts = [pick];
    if (st.model === '__other') parts.push(modelOther);
    if (sel) parts.push(h('div', { class: 'minfo' }, [sel.description, sel.context ? `contexto ${fmtTok(sel.context)}` : '', sel.maxOutput ? `salida máx. ${fmtTok(sel.maxOutput)}` : '', sel.fast ? 'modo rápido' : ''].filter(Boolean).join(' · ')));
    // Esfuerzo: una barra con una parada por nivel; la primera es "por defecto del modelo".
    const eff = sel?.efforts || [];
    if (eff.length) {
      const steps = ['', ...eff];
      const lab = v => v === '' ? 'por defecto' + (sel.defaultEffort ? ` (${EFFORT_TXT[sel.defaultEffort]})` : '') : EFFORT_TXT[v] || v;
      const out = h('b', {}, lab(st.effort));
      const bar = h('input', { type: 'range', min: '0', max: String(steps.length - 1), step: '1', value: String(Math.max(0, steps.indexOf(st.effort))), style: { padding: '0' } });
      bar.addEventListener('input', () => { st.effort = steps[+bar.value]; out.textContent = lab(st.effort); });
      parts.push(h('div', { class: 'field', style: { marginTop: '4px' } }, h('label', {}, 'Pensamiento: ', out), bar,
        h('div', { class: 'ticks' }, ...steps.map(v => h('span', {}, v === '' ? 'defecto' : EFFORT_TXT[v] || v)))));
    }
    modelBox.replaceChildren(...parts);
  };
  const loadModels = async () => {
    if (loadedFor === st.profile) return;
    loadedFor = st.profile;
    catalog = null; paintModels();
    let res = { models: [], current: '' };
    try { res = await api('GET', `/api/profiles/${encodeURIComponent(st.profile)}/models`); } catch (e) { fail(e); }
    if (loadedFor !== st.profile) return; // se cambió de cuenta mientras cargaba
    catalog = res;
    if (st.model && st.model !== '__other' && !res.models.some(m => m.value === st.model)) { st.model = ''; st.effort = ''; }
    paintModels();
  };
  const osec = (title, hint, ...body) => h('section', { class: 'osec' }, h('h4', {}, title, hint ? h('small', {}, hint) : null), ...body);
  // Pantalla completa: la interfaz de claude que maneja el mouse. Hace falta para el hover de imágenes del plugin
  // image-preview; a cambio, copiar texto con el mouse pasa a ser con Shift y el scroll lo maneja claude.
  const fsBox = h('input', { type: 'checkbox' });
  fsBox.checked = st.fullscreen;
  fsBox.addEventListener('change', () => { st.fullscreen = fsBox.checked; pref.set('fullscreen', st.fullscreen); });
  const fsField = h('label', { class: 'fsrow', title: 'Claude pasa a su interfaz de pantalla completa (tui: fullscreen) solo en esta sesión.' }, fsBox,
    h('span', {}, h('b', {}, 'Pantalla completa'), h('small', {}, 'Claude maneja el mouse y el scroll. Permite ver las imágenes pasando el mouse (plugin image-preview). Para copiar texto: Shift + arrastrar.')));
  // Permiso total: claude con --dangerously-skip-permissions. Arranca siempre destildado y no se recuerda: es una decisión por
  // sesión, no una preferencia que quede prendida sin darse cuenta.
  const skipBox = h('input', { type: 'checkbox' });
  const skipField = h('label', { class: 'fsrow skiprow', title: 'claude --dangerously-skip-permissions' }, skipBox,
    h('span', {}, h('b', {}, 'Permiso total'), h('small', {}, 'Claude no pide permiso para nada: edita, borra y ejecuta comandos sin preguntar. Usalo solo en carpetas y repos en los que confiás.')));
  // Vista: Claude en la terminal o en el modo chat (la misma conversación con mensajes y tarjetas). Se recuerda: es una forma de
  // trabajar, no una decisión por sesión. Se puede cambiar después desde la cabecera de la sesión.
  const modeSel = h('div', { class: 'nseg', role: 'group', 'aria-label': 'Vista de la sesión' });
  const modeField = h('div', { class: 'field' }, h('label', {}, 'Vista'), modeSel);
  const paintMode = () => {
    modeSel.replaceChildren(...[['', 'Terminal'], ['chat', 'Chat']].map(([m, l]) => h('button', { type: 'button', class: m === st.mode ? 'on' : '', 'aria-pressed': String(m === st.mode),
      onclick: () => { st.mode = m; pref.set('newmode', m); paintMode(); paint(); } }, l)));
  };
  const secModel = osec('Cómo arranca', 'modelo, pensamiento y carga', modeField, modelField, rtField, fsField, skipField);
  const shellNote = h('div', { class: 'muted' }, 'Una terminal sin Claude no usa modelo ni perfil de arranque.');
  // Orquestación: el armado completo (carpetas, roles y límites) vive en su propia ventana, para que esta no cambie de forma.
  const openOrq = async () => {
    orq.refresh();
    await modal('Orquestación', [h('div', { class: 'nsd orqsub' }, orq.el)], 'Listo', () => true);
  };
  const secOrq = osec('Orquestación', null,
    h('div', {}, h('button', { class: 'btn', type: 'button', onclick: openOrq }, 'Configurar orquestación…')));
  const jiraField = jiraPickField();
  const nsl = h('div', { class: 'nsl' }), nsm = h('div', { class: 'nsr' });
  const paint = () => {
    acc.replaceChildren(...S.profiles.map(p => h('option', { value: p.name, selected: p.name === st.profile }, accLabel(p))));
    accDot.style.background = profile(st.profile).color;
    const ai = authOf[st.profile];
    accInfo.textContent = ai ? [ai.email, ai.org && ai.org !== ai.email + "'s Organization" ? ai.org : ''].filter(Boolean).join(' · ') : '';
    kind.replaceChildren(...[['claude', 'Claude'], ['orq', 'Orquestador'], ['shell', 'Shell']].map(([k, l]) => {
      const off = k === 'orq' && S.orchOff; // el servidor dice por qué no se puede (por ejemplo, Windows)
      return h('button', { type: 'button', class: k === st.kind ? 'on' : '', disabled: off ? true : null, title: off || null, onclick: () => { st.kind = k; paint(); paintWt(); } }, l);
    }));
    paintRuntime();
    // La forma de la ventana no cambia con el tipo: solo lo que hay a la derecha.
    modelField.style.display = rtField.style.display = fsField.style.display = skipField.style.display = st.kind === 'shell' ? 'none' : '';
    modeField.style.display = st.kind === 'claude' ? '' : 'none'; // el orquestador arranca en la terminal
    if (st.kind === 'claude' && st.mode === 'chat') fsField.style.display = 'none'; // la pantalla completa es de la terminal
    paintMode();
    shellNote.style.display = st.kind === 'shell' ? '' : 'none';
    secOrq.style.display = st.kind === 'orq' ? '' : 'none';
    loadModels();
  };
  const useDefault = async () => {
    try { const r = await api('PUT', '/api/settings', { defaultCwd: cwd.value.trim() }); S.settings.defaultCwd = r.defaultCwd; toast('Carpeta por defecto guardada: ' + home(r.defaultCwd), 'var(--ok)'); } catch (e) { fail(e); }
  };
  secModel.append(shellNote);
  // Retomar una conversación ya cerrada: crea una sola sesión con --resume, en la carpeta y con la cuenta que la crearon.
  async function resumeFrom(onlyCwd = '') {
    const c = await pickChat(st.profile, onlyCwd);
    if (!c) return;
    const ws = wsSel.value, nm = name.value.trim();
    root.closest('.veil')._cancel(); // cierra «Nueva sesión»: queda solo la sesión retomada
    createSession({ workspace: ws, profile: c.profile, cwd: c.path, kind: 'claude', name: nm || c.name, resume: c.id });
  }
  const resumeBtn = h('button', { class: 'btn', type: 'button', title: 'Elegir una conversación anterior de cualquier cuenta y carpeta', onclick: () => resumeFrom() }, 'Retomar un chat anterior…');
  nsl.append(
    h('div', {}, resumeBtn),
    h('div', { class: 'ngrid' },
      h('div', { class: 'field' }, h('label', {}, 'Cuenta'), h('div', { class: 'accsel' }, accDot, acc), accInfo),
      h('div', { class: 'field' }, h('label', {}, 'Tipo'), kind)),
    osec('Carpeta', 'dónde trabaja la sesión', cwd, folder.dirs, histRow,
      h('div', {}, h('button', { class: 'btn', onclick: useDefault, title: 'Con esta carpeta va a arrancar siempre "nueva sesión"' }, 'Usar como carpeta por defecto')), wtRow));
  // «Cómo se muestra» (workspace y nombre) va arriba de la columna derecha: la izquierda ya es larga con la lista de carpetas y obligaba a
  // bajar con el scroll para llegar a lo que más se completa.
  nsm.append(osec('Cómo se muestra', null, h('div', { class: 'ngrid' },
    h('div', { class: 'field' }, h('label', {}, 'Workspace'), wsSel),
    h('div', { class: 'field' }, h('label', {}, 'Nombre'), name))), secModel, secOrq, jiraField.el);
  for (const p of S.profiles) api('GET', `/api/profiles/${encodeURIComponent(p.name)}/auth`).then(i => { authOf[p.name] = i; paint(); }).catch(() => {});
  root.className = 'nsd two';
  root.append(nsl, nsm);
  paint();
  checkRepo();
  checkHist();
  const result = await modal('Nueva sesión', [root], 'Crear', () => {
    if (!cwd.value.trim()) { toast('Falta la carpeta', 'var(--bad)'); return undefined; }
    if (wtBox.checked && !name.value.trim()) { toast('Con un worktree el nombre es obligatorio: de ahí salen la carpeta y la rama', 'var(--bad)'); name.focus(); return undefined; }
    const claude = st.kind !== 'shell';
    let orch;
    if (st.kind === 'orq') { try { orch = orq.get(); } catch (e) { toast(e.message, 'var(--bad)'); return undefined; } }
    return { workspace: wsSel.value, profile: st.profile, kind: claude ? 'claude' : 'shell', orchestrator: orch, cwd: cwd.value.trim(), name: name.value.trim(),
      model: !claude ? '' : st.model === '__other' ? modelOther.value.trim() : st.model, effort: claude ? st.effort : '', runtime: claude ? st.runtime : '', fullscreen: claude && st.fullscreen, skipPermissions: claude && skipBox.checked, worktree: wtBox.checked && st.kind !== 'orq', mode: st.kind === 'claude' ? st.mode : '', _jira: jiraField.get() };
  });
  orq.dispose();
  if (result) createSession(result);
}
