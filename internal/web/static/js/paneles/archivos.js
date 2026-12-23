'use strict';
// ------------------------------------------------------------------ panel de archivos
// F recuerda en qué carpeta está el panel y la "firma" de lo último pintado: así el refresco automático solo repinta
// si cambió algo (archivos, marcas de git) y se queda en la misma carpeta con el mismo scroll.
const F = { sid: null, path: '.', sig: '' };

// Estado de git de cada ruta, relativa a la carpeta de la sesión (git la da relativa a la raíz del repo).
function gitMarks(s, g) {
  const marks = new Map(), dirs = new Map();
  if (!g.repo || !g.root) return { marks, dirs };
  const root = g.root.replace(/\/$/, ''), cwd = s.cwd.replace(/\/$/, '');
  if (cwd !== root && !cwd.startsWith(root + '/')) return { marks, dirs };
  const pre = cwd === root ? '' : cwd.slice(root.length + 1) + '/';
  for (const f of g.files) {
    if (!f.path.startsWith(pre)) continue; // cambios del repo fuera de la carpeta de la sesión
    const rel = f.path.slice(pre.length);
    const letter = f.kind === 'untracked' ? 'U' : f.kind === 'conflict' ? 'C' : f.y !== '.' ? f.y : f.x;
    marks.set(rel, { letter, cls: f.kind === 'untracked' ? 'Q' : letter });
    for (let i = rel.indexOf('/'); i > 0; i = rel.indexOf('/', i + 1)) dirs.set(rel.slice(0, i), (dirs.get(rel.slice(0, i)) || 0) + 1);
  }
  return { marks, dirs };
}
const MARK_TIP = { M: 'Modificado', A: 'Agregado', D: 'Eliminado', R: 'Renombrado', C: 'Conflicto de merge', U: 'Sin seguimiento (nuevo)', T: 'Cambió el tipo' };

async function fetchFiles(s, path) {
  const [d, g] = await Promise.all([api('GET', `/api/sessions/${s.id}/files?path=${encodeURIComponent(path)}`), gitSnap(s)]);
  return { d, g, sig: JSON.stringify([d.path, d.entries, g.repo && g.files.map(f => f.path + f.x + f.y)]) };
}

async function renderFiles(body, s, path, stale) {
  if (F.sid !== s.id) { F.sid = s.id; F.path = '.'; }
  let r;
  try { r = await fetchFiles(s, path); } catch (e) { if (!stale()) body.replaceChildren(h('div', { class: 'rsec muted' }, String(e.message))); return; }
  if (stale()) return;
  F.path = r.d.path; F.sig = r.sig;
  paintFiles(body, s, r, stale);
}

function paintFiles(body, s, { d, g }, stale) {
  const { marks, dirs } = gitMarks(s, g);
  const parts = d.path === '.' ? [] : d.path.split('/');
  const pre = d.path === '.' ? '' : d.path + '/';
  const here = new Set(d.entries.map(e => e.name));
  // Borrados: ya no están en la carpeta, pero git los recuerda; se muestran tachados para que no "desaparezcan" sin avisar.
  const gone = [...marks].filter(([rel, m]) => m.letter === 'D' && rel.startsWith(pre) && !rel.slice(pre.length).includes('/') && !here.has(rel.slice(pre.length)))
    .map(([rel]) => ({ name: rel.slice(pre.length), dir: false, gone: true }));
  const entries = [...d.entries, ...gone].sort((a, b) => (b.dir - a.dir) || a.name.toLowerCase().localeCompare(b.name.toLowerCase()));
  const go = p => renderFiles(body, s, p, stale);
  const top = body.scrollTop;
  body.replaceChildren(
    h('div', { class: 'path' }, ib('Actualizar la lista', 'refresh', () => go(d.path)), ib('Abrir esta carpeta en VS Code', 'vscode', () => openExt('vscode', s.cwd.replace(/\/$/, '') + (d.path === '.' ? '' : '/' + d.path))), h('a', { onclick: () => go('.') }, base(s.cwd)),
      ...parts.flatMap((p, i) => ['/', h('a', { onclick: () => go(parts.slice(0, i + 1).join('/')) }, p)])),
    h('div', { class: 'rsec' }, entries.map(e => {
      const rel = pre + e.name, m = marks.get(rel), n = e.dir ? dirs.get(rel) : 0;
      return h('div', { class: 'frow' + (e.gone ? ' gone' : ''), title: rel + (m ? '\n' + MARK_TIP[m.letter] : n ? `\n${n} archivo${n === 1 ? '' : 's'} con cambios` : ''),
        onclick: () => e.gone ? null : e.dir ? go(rel) : showFile(s, rel),
        oncontextmenu: ev => { ev.preventDefault(); if (!e.gone) menu(ev, fileMenu(s, rel, e.dir)); },
      }, h('span', { class: 'st', style: { color: e.dir ? 'var(--accent)' : 'var(--dim)' } }, e.dir ? '▸' : '·'),
        h('span', { class: 'fp' + (m ? ' ' + m.cls : ''), style: { direction: 'ltr' } }, e.name),
        n ? h('span', { class: 'dirty' }, '●') : null,
        m ? h('span', { class: 'st ' + m.cls }, m.letter) : null);
    }), entries.length ? null : h('div', { class: 'muted' }, 'Carpeta vacía.')));
  body.scrollTop = top;
}

// Refresco automático: solo corre mientras la pestaña de archivos está a la vista y la ventana visible. Consulta la carpeta y
// el estado de git y repinta únicamente si la firma cambió. No hay polling permanente: fuera de ese caso no pide nada.
let filesBusy = false;
async function filesTick() {
  if (filesBusy || document.hidden || S.rtab !== 'files' || document.body.classList.contains('noright')) return;
  const s = sessionById(S.sel), body = $('#rbody');
  if (!s || F.sid !== s.id) return;
  filesBusy = true;
  const req = rightReq;
  try {
    const r = await fetchFiles(s, F.path);
    if (req !== rightReq || S.rtab !== 'files' || S.sel !== s.id || r.sig === F.sig) return;
    F.sig = r.sig;
    paintFiles(body, s, r, () => req !== rightReq);
  } catch { /* la carpeta pudo desaparecer; el próximo ciclo reintenta */ } finally { filesBusy = false; }
}
// La rama de la cabecera se actualiza más despacio: cambia mucho menos que los archivos.
setInterval(() => {
  if (document.hidden) return;
  filesTick();
  for (const el of document.querySelectorAll('.pane[data-id]')) {
    const s = sessionById(el.dataset.id);
    if (s) gitSnap(s, 9000);
  }
}, 3000);

let notesTimer;
