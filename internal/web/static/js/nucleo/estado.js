'use strict';
// ------------------------------------------------------------------ estado
const S = {
  workspaces: [], sessions: [], profiles: [],
  sel: pref.get('sel', null),          // sesión elegida
  view: pref.get('view', 'tabs'),      // tabs | grid
  activas: pref.get('activas', false), // vista «Activas»: pestañas de todos los workspaces en vez de las de uno
  zen: false,                          // modo foco: una sola terminal a pantalla completa
  rtab: pref.get('rtab', 'git'),
  doc: null, docs: [],                 // archivos abiertos en la pestaña Visor
  prev: {},                            // estado anterior de cada sesión, para avisar cambios
  usage: {},                           // cuenta -> uso de los límites de 5 h y semanal
  tasks: [],
  jobs: [], runs: [],                  // workers de los orquestadores y sus ramas de integración
  tfilter: pref.get('tfilter', 'all'), ttag: '',
  settings: { theme: 'dark', accent: '', fontFamily: 'meslo', fontSize: 16, cursorStyle: 'block', cursorBlink: true, scrollback: 8000, noWebgl: true, defaultCwd: '' },
  recent: pref.get('recent', []),      // últimas sesiones abiertas, para el menú de recientes
};
// Recarga a propósito: avisa antes para que el cartel de «¿cerrar la ventana?» (arranque.js) no salte en una recarga nuestra.
const recargar = () => { S.recargando = true; location.reload(); };
const sessionById = id => S.sessions.find(s => s.id === id);
const wsById = id => S.workspaces.find(w => w.id === id);
// Nombre para mostrar: con el id corto cuando otra sesión del workspace se llama igual (lo marca el servidor).
const sName = s => s.tag ? `${s.name} · ${s.tag}` : s.name;
const profile = name => S.profiles.find(p => p.name === name) || { name, label: name, color: '#8b93a7' };
const activeWs = () => sessionById(S.sel)?.workspace || (wsById(pref.get('ws', null)) ? pref.get('ws', null) : S.workspaces[0]?.id);
const wsSessions = id => S.sessions.filter(s => s.workspace === id);
// Lo que muestran las pestañas y la grilla. En «Activas» se queda también la sesión elegida aunque ya no esté activa,
// para que su pestaña no desaparezca mientras la mirás.
// Las pestañas (y la grilla) muestran solo lo que está en uso: las sesiones activas (trabajando, terminadas o que te esperan) y
// la que estás mirando. Las inactivas siguen vivas y se abren desde el árbol; con todas a la vista la barra no entraba. En la
// vista Activas son las de todos los workspaces; si no, las del workspace actual.
const stageSessions = () => (S.activas ? S.sessions : wsSessions(activeWs())).filter(s => ACTIVE_STATES.includes(s.state) || s.id === S.sel);

function setActivas(on) { S.activas = on; pref.set('activas', on); }
function enterActivas() {
  setActivas(true);
  if (pref.get('activasCollapsed', false)) pref.set('activasCollapsed', false);
  const list = stageSessions();
  if (!list.some(s => s.id === S.sel) && list[0]) S.sel = list[0].id;
  jiraSel = null;
  pbHide();
  render();
  requestAnimationFrame(() => T.get(S.sel)?.term.focus());
}

// Aviso en la ventana cuando una cuenta llega al tope de un límite. Compara con la lectura anterior, así que al abrir la página
// no avisa de cuentas que ya estaban agotadas. El clic abre «Nueva sesión» con otra cuenta que tenga margen, en la carpeta de la
// sesión que se está mirando: la conversación no se puede pasar de una cuenta a otra, pero la carpeta sí.
function limitWatch(prev, cur) {
  if (!prev || !Object.keys(prev).length) return;
  for (const p of S.profiles) {
    for (const [k, txt] of [['five_hour', '5 h'], ['seven_day', 'semanal']]) {
      const was = prev[p.name]?.[k]?.pct, now = cur[p.name]?.[k]?.pct;
      if (typeof now !== 'number' || now < 100 || (typeof was === 'number' && was >= 100)) continue;
      const free = S.profiles.find(o => o.name !== p.name && !(cur[o.name]?.five_hour?.pct >= 100) && !(cur[o.name]?.seven_day?.pct >= 100));
      const at = cur[p.name][k].resets_at;
      const hora = typeof at === 'number' ? ` (se renueva a las ${new Date(at * 1000).toLocaleTimeString('es', { hour: '2-digit', minute: '2-digit' })})` : '';
      toast(`⚠ La cuenta ${p.label || p.name} llegó al límite ${txt}${hora}.${free ? ` Clic: nueva sesión con ${free.label || free.name}` : ''}`, 'var(--warn)',
        free ? () => newSessionDialog({ profile: free.name, cwd: sessionById(S.sel)?.cwd }) : undefined);
    }
  }
}

async function refresh() {
  const [st, usage] = await Promise.all([api('GET', '/api/state'), api('GET', '/api/usage').catch(() => ({}))]);
  const prevUsage = S.usage;
  S.usage = usage || {};
  limitWatch(prevUsage, S.usage);
  S.onUsage?.();
  // El servidor se reinició: la interfaz va embebida en el binario, así que hay que recargarla para tener la versión nueva.
  if (S.boot && st.boot && st.boot !== S.boot) { toast('Servidor reiniciado: recargando…', 'var(--ok)'); setTimeout(recargar, 900); }
  S.boot = st.boot || S.boot;
  let gitStale = false;
  for (const s of st.sessions) {
    const before = S.prev[s.id];
    if (before && before !== s.state && (s.state === 'done' || s.state === 'attention') && (s.id !== S.sel || !document.hasFocus())) {
      toast(`${s.state === 'done' ? '✔ Terminó' : '❗ ' + (WAIT_TXT[s.wait] ? stateTxt(s)[0].toUpperCase() + stateTxt(s).slice(1) : 'Te espera')} · ${s.name}${s.detail && s.state === 'attention' ? ' — ' + s.detail : ''}`,
        s.state === 'done' ? 'var(--ok)' : 'var(--bad)', () => select(s.id));
    }
    // Claude terminó de trabajar en la sesión que se está mirando: seguramente cambió archivos.
    if (before && before !== s.state && s.state === 'done' && s.id === S.sel) gitStale = true;
    S.prev[s.id] = s.state;
  }
  if (gitStale && S.rtab === 'git') $('#rbody').dataset.key = '';
  S.workspaces = st.workspaces;
  S.orchOff = st.orchOff || '';
  // Versión del servidor que corre: commit con el que se compiló. Un «+» es que tenía cambios sin commitear.
  const ver = document.getElementById('ver'), v = st.version;
  if (ver && v) {
    ver.textContent = v.commit + (v.modified ? '+' : '');
    ver.title = 'Versión instalada: commit ' + v.commit + (v.time ? ' del ' + new Date(v.time).toLocaleString() : '') + (v.modified ? ' (compilada con cambios sin commitear)' : '');
  }
  S.sessions = st.sessions;
  S.recvAt = Date.now();
  assignSessionColors();
  S.tasks = st.tasks || [];
  S.jobs = st.jobs || [];
  S.runs = st.runs || [];
  orchNotify(S.jobs);
  if (S.sel && !sessionById(S.sel)) S.sel = null;
  if (!S.sel) S.sel = wsSessions(activeWs())[0]?.id || null;
  render();
}

// Los avisos del servidor pueden llegar en ráfaga (varias sesiones trabajando a la vez). Cada refresh pide el estado y
// rehace la pantalla, así que se juntan: como mucho uno cada 400 ms y nunca dos en vuelo a la vez.
let refreshBusy = false, refreshAgain = false, refreshT = 0;
function refreshSoon() {
  if (refreshBusy) { refreshAgain = true; return; }
  if (refreshT) return;
  refreshT = setTimeout(async () => {
    refreshT = 0; refreshBusy = true;
    try { await refresh(); } catch {}
    refreshBusy = false;
    if (refreshAgain) { refreshAgain = false; refreshSoon(); }
  }, 400);
}

function connectEvents() {
  const ws = new WebSocket(`${location.protocol === 'https:' ? 'wss' : 'ws'}://${location.host}/ws/events`);
  // cm:changed: el chat (isla React) escucha esto para volver a pedir los permisos abiertos.
  ws.onmessage = () => { refreshSoon(); jiraEventsSoon(); dispatchEvent(new Event('cm:changed')); };
  ws.onclose = () => setTimeout(connectEvents, 1500);
  ws.onopen = () => { refresh().catch(fail); sendFocus(ws); };
  S.evWs = ws;
}
// El servidor usa esto para no notificar al escritorio mientras estás mirando la ventana.
function sendFocus(ws = S.evWs) { try { if (ws?.readyState === 1) ws.send(JSON.stringify({ t: 'focus', on: document.hasFocus() })); } catch {} }
addEventListener('focus', () => sendFocus()); addEventListener('blur', () => sendFocus());

// activas: dónde queda la vista. Por defecto sigue en «Activas» si esa sesión está entre las pestañas de ahí; las filas de
// un workspace pasan false para volver a ese workspace.
function select(id, activas = S.activas && stageSessions().some(x => x.id === id)) {
  const s = sessionById(id);
  if (!s) return;
  setActivas(activas);
  S.sel = id;
  jiraSel = null;
  pbHide();
  pref.set('sel', id);
  pref.set('ws', s.workspace);
  S.recent = [id, ...S.recent.filter(x => x !== id)].slice(0, 12);
  pref.set('recent', S.recent);
  const w = wsById(s.workspace);
  // En «Activas» no se abre el workspace de origen: lo que esté plegado se queda plegado.
  if (w?.collapsed && !activas) patchWs(w.id, { collapsed: false });
  render();
  // En modo chat el foco va a la caja del mensaje: la terminal estacionada es el shell y lo que se tipee iría ahí.
  requestAnimationFrame(() => s.mode === 'chat' ? CHATS.get(id)?.querySelector('textarea')?.focus() : T.get(id)?.term.focus());
}
