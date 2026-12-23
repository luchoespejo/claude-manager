'use strict';
// ------------------------------------------------------------------ links en la terminal
// URLs y rutas de archivo se vuelven clicables. El clic no abre directo: muestra un menú con lo
// que se puede hacer (navegador, vista previa, VS Code, carpeta...), como en Alethe.
const LINK_EXT = new Set('md txt go js mjs cjs ts tsx jsx json py cs csproj sln html htm css scss yml yaml toml ini env sh bash zsh sql rs java kt xml svg png jpg jpeg gif webp pdf log lock cfg conf rb php c h cpp hpp vue svelte dart gradle tf proto'.split(' '));
const LINK_RE = /https?:\/\/[^\s"'<>`]+|(?:~\/|\.{1,2}\/|\/)?(?:[\w.@+-]+\/)*[\w@+-][\w.@+-]*\.[A-Za-z0-9]{1,10}(?::\d+){0,2}/g;
function findLinks(text) {
  const out = [];
  let m;
  LINK_RE.lastIndex = 0;
  while ((m = LINK_RE.exec(text))) {
    let t = m[0];
    if (/^https?:/.test(t)) {
      t = t.replace(/[.,;:!?'")\]}>]+$/, '');
      out.push({ kind: 'url', text: t, start: m.index });
      continue;
    }
    t = t.replace(/[.,;:]+$/, '');
    const [p, line] = t.split(':');
    const ext = p.split('.').pop().toLowerCase();
    // Sin barra y sin una extensión conocida, es más probable que sea texto (v1.2, e.g.) que una ruta.
    if (/^[\d.]+$/.test(p) || (!p.includes('/') && !LINK_EXT.has(ext))) continue;
    out.push({ kind: 'path', text: t, path: p, line: +line || 0, start: m.index });
  }
  return out;
}
// Una ruta larga se parte en varias filas del terminal (xterm marca las continuaciones con isWrapped): hay que buscar el link en
// el renglón lógico entero, no fila por fila. Antes cada pedazo era un link distinto y apuntaba a una ruta relativa que no existe.
function linkProvider(term, sid) {
  return {
    provideLinks(y, cb) {
      const buf = term.buffer.active, cols = term.cols;
      let top = y - 1;
      while (top > 0 && buf.getLine(top)?.isWrapped) top--;
      let text = '';
      for (let r = top; ; r++) {
        const row = buf.getLine(r);
        if (!row || (r > top && !row.isWrapped)) break;
        text += row.translateToString(false).padEnd(cols).slice(0, cols);
      }
      const at = o => ({ x: (o % cols) + 1, y: top + Math.floor(o / cols) + 1 });
      const links = findLinks(text).map(l => ({
        text: l.text,
        range: { start: at(l.start), end: at(l.start + l.text.length - 1) },
        decorations: { underline: true, pointerCursor: true },
        activate: e => linkMenu(e, l, sid, () => dirHints(buf, top, text.slice(0, l.start))),
      })).filter(l => l.range.start.y <= y && l.range.end.y >= y);
      cb(links.length ? links : undefined);
    },
  };
}
// Carpetas nombradas antes del link, de la más cercana a la más lejana. Claude suele escribir «quedó en docs/plan/:»
// y listar abajo solo los nombres; el servidor prueba primero esas carpetas (ver resolveLink en el servidor).
// Se miran hasta 40 renglones hacia arriba: más lejos ya suele ser otra respuesta.
const DIR_RE = /(?:~\/|\.{1,2}\/|\/)?(?:[\w.@+-]+\/)+(?![\w.@+-])/g;
function dirHints(buf, top, before) {
  const hints = [];
  const take = text => {
    text = text.replace(/https?:\/\/\S+/g, m => ' '.repeat(m.length));
    const found = [];
    for (const m of text.matchAll(DIR_RE)) found.push({ at: m.index, dir: m[0] });
    for (const l of findLinks(text)) if (l.kind === 'path' && l.path.includes('/')) found.push({ at: l.start, dir: l.path.slice(0, l.path.lastIndexOf('/') + 1) });
    found.sort((a, b) => b.at - a.at);
    for (const f of found) if (hints.length < 5 && !hints.includes(f.dir)) hints.push(f.dir);
  };
  take(before);
  for (let r = top - 1, seen = 0; r >= 0 && seen < 40 && hints.length < 5; seen++) {
    let s = r;
    while (s > 0 && buf.getLine(s)?.isWrapped) s--;
    let text = '';
    for (let i = s; i <= r; i++) text += buf.getLine(i)?.translateToString(i === r) ?? '';
    take(text);
    r = s - 1;
  }
  return hints;
}
// Todo lo que se abre afuera pasa por el servidor: así las URL van al navegador predeterminado del sistema y no al
// Chromium que hace de ventana de la app (window.open abriría ahí).
const openExt = (how, target, extra = {}) => api('POST', '/api/open', { how, target, ...extra }).catch(fail);
// Una URL va al navegador predeterminado de la PC. Si la interfaz se usa desde otro equipo, /api/open está cerrada (la abriría
// en la PC, no en ese equipo): ahí la abre el navegador que se está usando.
const LOCAL_UI = ['127.0.0.1', 'localhost', '[::1]'].includes(location.hostname);
const openUrl = url => LOCAL_UI ? openExt('browser', url) : window.open(url, '_blank', 'noopener');
async function linkMenu(e, l, sid, hints) {
  const s = sessionById(sid);
  if (l.kind === 'url') {
    const local = /^https?:\/\/(localhost|127\.0\.0\.1|0\.0\.0\.0|\[::1\])(:|\/|$)/.test(l.text);
    return menu(e, [
      { header: l.text },
      { label: 'Abrir en el navegador', run: () => openUrl(l.text) },
      { label: 'Vista previa en la app', key: local ? '' : 'puede no cargar', run: () => viewer(l.text, h('iframe', { class: 'prev', src: l.text.replace('0.0.0.0', '127.0.0.1') })) },
      { label: 'Copiar URL', run: () => copy(l.text) },
    ]);
  }
  let r = { exists: false, path: l.path };
  const q = hints().map(d => `&hint=${encodeURIComponent(d)}`).join('');
  try { r = await api('GET', `/api/resolve?session=${sid}&path=${encodeURIComponent(l.path)}${q}`); } catch {}
  const lineTxt = l.line ? ` (línea ${l.line})` : '';
  // Hay varios archivos que terminan igual: se elige cuál, cada uno con su propio submenú.
  if (r.candidates?.length) {
    return menu(e, [
      { header: `${r.candidates.length} archivos se llaman ${l.path}` + lineTxt },
      ...r.candidates.map(c => ({ label: home(c.path), sub: () => fileActions(s, c, l.line) })),
    ]);
  }
  menu(e, [{ header: home(r.path) + lineTxt }, ...fileActions(s, r, l.line)]);
}
function fileActions(s, r, line) {
  const plain = [{ label: 'Abrir en VS Code', run: () => openExt('vscode', r.path, { line }) }, { label: 'Mostrar en la carpeta', run: () => openExt('folder', r.path) }, { label: 'Copiar ruta', run: () => copy(r.path) }];
  return !r.exists ? [{ label: 'No existe en esta máquina', disabled: true }]
    : r.dir ? plain
    : r.readable ? docItems(s, r.path, line)
    : [{ label: 'Fuera de tu carpeta o reservado: solo VS Code', disabled: true }, ...plain];
}
// Claude Code dibuja las citas con una barra a la izquierda de cada renglón; al copiar con el mouse viaja pegada al texto.
// Si TODOS los renglones con texto empiezan con la barra, es una cita entera: se copia sin ella.
function cleanSelection(text) {
  const lines = text.split('\n'), bar = /^\s*[│┃▎▏] ?/;
  const con = lines.filter(l => l.trim());
  return con.length && con.every(l => bar.test(l)) ? lines.map(l => l.replace(bar, '')).join('\n') : text;
}
const copy = text => navigator.clipboard.writeText(text).then(() => toast('Copiado'), fail);
const typeInto = (sid, text) => { const t = T.get(sid); if (t?.ws?.readyState === 1) t.ws.send(JSON.stringify({ t: 'i', d: text })); select(sid); };
// Las rutas que el chat (isla React) muestra en `código` llegan como evento: mismo menú que un link de la terminal. Las pistas de
// carpeta no hacen falta: el servidor resuelve contra la carpeta de la sesión.
addEventListener('cm:abrir-ruta', e => {
  const { sid, path, line, x, y } = e.detail || {};
  if (sid && path) linkMenu({ clientX: x, clientY: y }, { kind: 'path', path, line: line || 0 }, sid, () => []);
});
