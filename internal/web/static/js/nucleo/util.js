'use strict';
// ------------------------------------------------------------------ utilidades
const $ = (s, el = document) => el.querySelector(s);
const h = (tag, attrs = {}, ...kids) => {
  const el = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) {
    if (v == null || v === false) continue;
    if (k.startsWith('on')) el.addEventListener(k.slice(2), v);
    else if (k === 'style' && typeof v === 'object') for (const [p, val] of Object.entries(v)) el.style.setProperty(p.startsWith('--') ? p : p.replace(/[A-Z]/g, c => '-' + c.toLowerCase()), val);
    else if (k === 'html') el.innerHTML = v;
    else el.setAttribute(k, v === true ? '' : v);
  }
  for (const kid of kids.flat()) if (kid != null && kid !== false) el.append(kid.nodeType ? kid : document.createTextNode(kid));
  return el;
};
// replaceChildren nativo escribe "null" como texto si le pasan null o false: se filtra acá una vez,
// así los paneles pueden usar `cond ? nodo : null` sin cuidarse.
const nativeReplace = Element.prototype.replaceChildren;
Element.prototype.replaceChildren = function (...kids) { return nativeReplace.apply(this, kids.flat().filter(k => k != null && k !== false)); };
const api = async (method, url, body) => {
  const r = await fetch(url, { method, headers: body ? { 'Content-Type': 'application/json' } : {}, body: body ? JSON.stringify(body) : undefined });
  if (!r.ok) throw new Error((await r.text()).trim() || r.statusText);
  return r.status === 204 ? null : (r.headers.get('content-type') || '').includes('json') ? r.json() : r.text();
};
// Lo que se guarda en el navegador son solo comodidades (paneles, pestaña elegida). Si falla, se sigue.
const pref = {
  get(k, d) { try { const v = localStorage.getItem('cpm3.' + k); return v == null ? d : JSON.parse(v); } catch { return d; } },
  set(k, v) { try { localStorage.setItem('cpm3.' + k, JSON.stringify(v)); } catch {} },
};
const base = p => p.replace(/\/+$/, '').split('/').pop() || '/';
const home = p => p.replace(/^\/home\/[^/]+/, '~');

// Color propio de cada sesión: sale del id y se recuerda (pref), así no cambia al cerrar otra sesión ni al reiniciar la app.
// Si el que le toca ya lo usa otra sesión abierta, se corre al siguiente libre. Va siempre con el nombre al lado: el color
// orienta de reojo, no es lo único que informa.
const SESSION_COLORS = ['#7aa2f7', '#4fbf8c', '#ee9159', '#e57fb0', '#b69cf2', '#4fc3d9', '#d9c24f', '#f07178'];
function assignSessionColors() {
  const map = pref.get('scolors', {});
  const live = new Set(S.sessions.map(o => o.id));
  const used = new Set(S.sessions.filter(o => map[o.id] != null).map(o => map[o.id]));
  let changed = false;
  for (const o of S.sessions) {
    if (map[o.id] != null) continue;
    let n = 0;
    for (const ch of String(o.id)) n = (n * 31 + ch.charCodeAt(0)) >>> 0;
    let i = n % SESSION_COLORS.length;
    for (let k = 0; k < SESSION_COLORS.length && used.has(i); k++) i = (i + 1) % SESSION_COLORS.length;
    map[o.id] = i; used.add(i); changed = true;
  }
  for (const id of Object.keys(map)) if (!live.has(id)) { delete map[id]; changed = true; } // sesiones que ya no existen
  if (changed) pref.set('scolors', map);
  S.scolors = map;
}
const sessionColor = s => SESSION_COLORS[(S.scolors || {})[s.id] ?? 0];

// Copia la ruta absoluta de la carpeta (no la versión con ~: otra sesión puede no resolverla igual) y marca el botón un instante.
// Cierra una ventana al hacer clic en el fondo, pero solo si el clic empezó Y terminó ahí. Al seleccionar texto y soltar el mouse
// fuera de la ventana el navegador manda el «click» al fondo (el ancestro común) y la ventana se cerraba sola a mitad de la selección.
function closeOnBackdrop(veil, close) {
  let down = false;
  veil.addEventListener('mousedown', e => { down = e.target === veil; });
  veil.addEventListener('click', e => { const ok = down && e.target === veil; down = false; if (ok) close(); });
}
function copyPathButton(s) {
  const b = ib('Copiar la ruta completa: ' + s.cwd, 'copy', () => {
    navigator.clipboard.writeText(s.cwd).then(() => {
      b.classList.add('ok'); b.replaceChildren(icon(ICONS.check)); toast('Ruta copiada');
      setTimeout(() => { b.classList.remove('ok'); b.replaceChildren(icon(ICONS.copy)); }, 2000);
    }, fail);
  });
  b.classList.add('cpath');
  return b;
}
const STATE_TXT = { idle: 'lista', working: 'trabajando', done: 'terminó', attention: 'te espera', error: 'error', ended: 'terminada', shell: 'shell' };
// Las que hacen algo o esperan algo (amarilla, verde, roja). Gris (lista) y círculo hueco (terminada) no cuentan.
const ACTIVE_STATES = ['working', 'done', 'attention'];
// «te espera» según lo que espere: una pregunta de claude o un permiso (s.wait lo manda el servidor; vacío = no se sabe).
const WAIT_TXT = { input: 'te pregunta', permission: 'pide permiso' };
const stateTxt = s => (s.state === 'attention' && WAIT_TXT[s.wait]) || STATE_TXT[s.state] || s.state;
const COLORS = ['#7aa2f7', '#4fd18b', '#ffb454', '#ff5d6c', '#c792ea', '#5fd7d7', '#ff8a3d', '#a6adbb'];
function toast(text, color, onclick) {
  // role: un error se anuncia al lector de pantalla al instante (alert); el resto, sin interrumpir (status).
  // Los errores duran más: seis segundos no alcanzan para leer una causa y decidir qué hacer.
  const bad = color === 'var(--bad)';
  const el = h('div', { role: bad ? 'alert' : 'status', title: 'Clic para cerrar', style: { '--c': color || 'var(--accent)' }, onclick: () => { onclick?.(); el.remove(); } }, text);
  $('#toast').append(el);
  setTimeout(() => el.remove(), bad ? 12000 : 6000);
}
const fail = e => toast(String(e.message || e), 'var(--bad)');
const icon = d => { const v = document.createElementNS('http://www.w3.org/2000/svg', 'svg'); v.setAttribute('viewBox', '0 0 24 24'); v.innerHTML = d; return v; };
const ICONS = {
  check: '<path d="M5 12.5l4.5 4.5L19 7.5"/>',
  refresh: '<path d="M21 12a9 9 0 1 1-3-6.7L21 8"/><path d="M21 3v5h-5"/>',
  fetch: '<path d="M12 4v12M7 11l5 5 5-5M5 20h14"/>',
  link: '<path d="M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1"/><path d="M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1"/>',
  ticket: '<path d="M3 9a2 2 0 0 0 0 6v3a1 1 0 0 0 1 1h16a1 1 0 0 0 1-1v-3a2 2 0 0 1 0-6V6a1 1 0 0 0-1-1H4a1 1 0 0 0-1 1z"/><path d="M14 5v14" stroke-dasharray="2 3"/>',
  pr: '<circle cx="6" cy="6" r="2"/><circle cx="6" cy="18" r="2"/><circle cx="18" cy="18" r="2"/><path d="M6 8v8M18 16V9a3 3 0 0 0-3-3h-3M14 4l-2 2 2 2"/>',
  code: '<path d="M8 6l-6 6 6 6M16 6l6 6-6 6"/>',
  // Logo de VS Code en contorno: el «<>» solo no decía qué programa abre.
  vscode: '<path d="M17.5 1.8L22.2 4.1V19.9L17.5 22.2L7.3 13.2L3.4 16.2L1.6 14.6L5.2 12L1.6 9.4L3.4 7.8L7.3 10.8Z"/><path d="M17.5 7.2V16.8L11.2 12Z"/>',
  folder: '<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>',
  focus: '<path d="M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5"/>',
  unfocus: '<path d="M9 4v5H4M15 4v5h5M9 20v-5H4M15 20v-5h5"/>',
  plus: '<path d="M12 5v14M5 12h14"/>',
  git: '<circle cx="6" cy="6" r="2"/><circle cx="6" cy="18" r="2"/><circle cx="18" cy="8" r="2"/><path d="M6 8v8M18 10c0 4-6 3-12 6"/>',
  copy: '<rect x="9" y="9" width="11" height="11" rx="2"/><path d="M5 15V6a2 2 0 0 1 2-2h9"/>',
  trash: '<path d="M4 7h16M10 11v6M14 11v6M6 7l1 13h10l1-13M9 7V4h6v3"/>',
  tasks: '<path d="M9 6h12M9 12h12M9 18h12"/><path d="M3 6l1 1 2-2M3 12l1 1 2-2M3 18l1 1 2-2"/>',
  files: '<path d="M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8z"/><path d="M14 3v5h5"/>',
  notes: '<path d="M4 4h16v13l-4 4H4z"/><path d="M16 21v-4h4M8 9h8M8 13h5"/>',
  info: '<circle cx="12" cy="12" r="9"/><path d="M12 11v6M12 7.5v.01"/>',
  clock: '<circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 2"/>',
  eye: '<path d="M2 12s4-7 10-7 10 7 10 7-4 7-10 7S2 12 2 12z"/><circle cx="12" cy="12" r="3"/>',
};
const ib = (title, ic, onclick) => h('button', { class: 'ib', title, 'aria-label': title, onclick: e => { e.stopPropagation(); onclick(e); } }, icon(ICONS[ic]));
const statusTxt = s => [s.status?.model, s.status?.context != null ? `ctx ${s.status.context}%` : ''].filter(Boolean).join(' · ');
