'use strict';
// ------------------------------------------------------------------ panel de git
// Mismo orden que Alethe: repo, rama, commit, cambios en árbol, entrantes/salientes y grafo.
// Escribe solo stage, unstage y commit. El push se hace en la terminal.
const G = { open: new Set(pref.get('gitOpen', ['conflicts', 'staged', 'changes', 'untracked', 'graph'])), closedDirs: new Set(), drafts: pref.get('gitMsgs', {}), detail: null, filter: '' };
const ago = at => { const m = (Date.now() / 1000 - at) / 60; return m < 1 ? 'recién' : m < 60 ? `hace ${Math.floor(m)} min` : m < 1440 ? `hace ${Math.floor(m / 60)} h` : `hace ${Math.floor(m / 1440)} d`; };
const LANE_COLORS = ['#7aa2f7', '#4fd18b', '#ffb454', '#c792ea', '#5fd7d7', '#ff8a3d', '#ff5d6c', '#a6adbb'];
const gitApi = (s, path, method = 'GET', body) => api(method, `/api/sessions/${s.id}/git${path}`, body);

async function renderGit(body, s, stale) {
  if (!body.firstChild || body.dataset.git !== s.id) body.replaceChildren(h('div', { class: 'g-empty' }, 'Leyendo repositorio…'));
  body.dataset.git = s.id;
  let g, graph, io;
  try {
    g = await gitApi(s, '');
    if (g.repo) [graph, io] = await Promise.all([gitApi(s, '/graph?limit=300'), gitApi(s, '/inout').catch(() => ({ upstream: false }))]);
  } catch (e) { if (!stale()) body.replaceChildren(h('div', { class: 'g-empty' }, String(e.message))); return; }
  if (stale()) return;
  if (!g.repo) { body.replaceChildren(h('div', { class: 'g-empty' }, 'Esta carpeta no es un repositorio git.')); return; }
  const scroll = body.scrollTop;
  const reload = () => { $('#rbody').dataset.key = ''; renderRight(); };
  const act = async (fn, okMsg) => { try { await fn(); if (okMsg) toast(okMsg, 'var(--ok)'); } catch (e) { fail(e); } reload(); };

  const conflicts = g.files.filter(f => f.kind === 'conflict');
  const staged = g.files.filter(f => f.kind !== 'conflict' && f.kind !== 'untracked' && f.x !== '.');
  const changes = g.files.filter(f => f.kind !== 'conflict' && f.kind !== 'untracked' && f.y !== '.');
  const untracked = g.files.filter(f => f.kind === 'untracked');

  // Caja de commit: Ctrl+Enter confirma. Si no hay nada en stage, ofrece agregar todo (como VS Code).
  const msg = h('textarea', { placeholder: 'Mensaje (Ctrl+Enter para hacer commit)', spellcheck: 'false' });
  // El borrador es por repositorio: uno global se colaba en el commit de otra carpeta al cambiar de sesión.
  const saveDraft = v => { if (v) G.drafts[g.root] = v; else delete G.drafts[g.root]; pref.set('gitMsgs', G.drafts); };
  msg.value = G.drafts[g.root] || '';
  msg.addEventListener('input', () => { saveDraft(msg.value); btn.disabled = !msg.value.trim(); });
  const doCommit = async () => {
    const text = msg.value.trim();
    if (!text) { toast('Falta el mensaje del commit', 'var(--bad)'); msg.focus(); return; }
    if (conflicts.length) { toast('Resolvé los conflictos antes de hacer commit', 'var(--bad)'); return; }
    let stageAll = false;
    if (!staged.length) {
      if (!changes.length && !untracked.length) { toast('No hay cambios para commitear'); return; }
      if (!(await confirmBox('No hay cambios en stage. ¿Agregar todos los cambios y hacer commit?', 'Agregar y commitear'))) return;
      stageAll = true;
    }
    btn.disabled = true; btn.textContent = 'Trabajando…';
    try {
      await gitApi(s, '/commit', 'POST', { message: text, stageAll });
      saveDraft('');
      toast('Commit creado. Para subirlo, hacé push en la terminal.', 'var(--ok)');
    } catch (e) { fail(e); }
    reload();
  };
  msg.addEventListener('keydown', e => { if (e.ctrlKey && e.key === 'Enter') { e.preventDefault(); doCommit(); } });
  const btn = h('button', { class: 'primary', onclick: doCommit, title: 'Hace commit de lo que está en stage. Los hooks del repo corren.' }, 'Commit');
  btn.disabled = !msg.value.trim();

  const branch = g.detached ? 'HEAD separado' : (g.branch || '?');
  const sections = [
    h('div', { class: 'g-head', title: g.root }, h('span', { class: 'rn' }, g.name),
      ib('Traer cambios del remoto (fetch: no toca tus archivos)', 'fetch', () => act(() => gitApi(s, '/fetch', 'POST'), 'Fetch hecho')),
      ib('Abrir el repo en VS Code', 'vscode', () => openExt('vscode', g.root)),
      ib('Mostrar la carpeta', 'folder', () => openExt('folder', g.root)),
      ib('Actualizar', 'refresh', reload)),
    h('div', { class: 'g-branch', title: g.upstream ? `Sigue a ${g.upstream}` : 'La rama no sigue a ninguna remota' },
      '⎇', h('span', {}, branch), h('span', { class: 'up' }, g.upstream ? '→ ' + g.upstream : 'sin remoto'),
      g.upstream ? h('span', { class: 'ab', title: 'Para subir o bajar: git push y git pull en la terminal' },
        h('b', { class: 'o' }, '↑' + (g.ahead || 0)), h('b', { class: 'i' }, '↓' + (g.behind || 0))) : null),
    h('div', { class: 'g-commit' }, msg, h('div', { class: 'row' }, btn)),
  ];

  const group = (key, title, files, mode, actions) => {
    if (!files.length) return null;
    const sec = h('div', { class: 'g-sec' + (G.open.has(key) ? '' : ' closed') });
    sec.append(h('div', { class: 'g-sh', onclick: () => toggleOpen(key, sec) }, chevron(), title, h('span', { class: 'n' }, String(files.length)),
      h('div', { class: 'acts' }, ...actions)),
      h('div', { class: 'g-sb' }, fileTree(s, key, files, mode)));
    return sec;
  };
  const stage = paths => act(() => gitApi(s, '/stage', 'POST', { paths }));
  const unstage = paths => act(() => gitApi(s, '/unstage', 'POST', { paths }));
  G.stage = stage; G.unstage = unstage;
  sections.push(
    group('conflicts', 'Conflictos de merge', conflicts, '', [h('button', { class: 'ib', title: 'Marcar todos como resueltos (stage)', onclick: e => { e.stopPropagation(); stage(conflicts.map(f => f.path)); } }, '+')]),
    group('staged', 'Cambios en stage', staged, 'staged', [h('button', { class: 'ib', title: 'Sacar todo de stage', onclick: e => { e.stopPropagation(); act(() => gitApi(s, '/unstage', 'POST', { all: true })); } }, '−')]),
    group('changes', 'Cambios', changes, '', [h('button', { class: 'ib', title: 'Agregar todos los cambios a stage', onclick: e => { e.stopPropagation(); stage(changes.map(f => f.path)); } }, '+')]),
    group('untracked', 'Sin seguimiento', untracked, 'untracked', [h('button', { class: 'ib', title: 'Agregar todos a stage', onclick: e => { e.stopPropagation(); stage(untracked.map(f => f.path)); } }, '+')]),
  );
  if (!g.files.length) sections.push(h('div', { class: 'g-empty' }, 'Working tree limpio: no hay cambios para commitear.'));

  // Entrantes y salientes (según el último fetch).
  if (io?.upstream) {
    const sec = h('div', { class: 'g-sec' + (G.open.has('io') ? '' : ' closed') });
    const n = io.incoming.length + io.outgoing.length;
    const list = (t, cs) => cs.length ? [h('h5', {}, t), ...cs.map(c => h('div', { class: 'c', title: `${c.subject}\n${c.author} · ${ago(+c.at)}` }, h('span', {}, c.hash), h('span', {}, c.subject)))] : [];
    sec.append(h('div', { class: 'g-sh', onclick: () => toggleOpen('io', sec) }, chevron(), 'Entrantes / salientes', h('span', { class: 'n' }, String(n))),
      h('div', { class: 'g-sb g-io' }, n ? [...list(`Para bajar (${io.incoming.length})`, io.incoming), ...list(`Para subir (${io.outgoing.length})`, io.outgoing)] : h('div', { class: 'g-empty' }, 'Nada para sincronizar (según el último fetch).')));
    sections.push(sec);
  }

  // Grafo de commits.
  const gsec = h('div', { class: 'g-sec' + (G.open.has('graph') ? '' : ' closed') });
  const search = h('input', { class: 'g-search', placeholder: 'Filtrar por asunto, hash, autor o ref…', value: G.filter, spellcheck: 'false' });
  const rows = h('div', {});
  const paint = () => rows.replaceChildren(...graphRows(s, graph, G.filter));
  search.addEventListener('input', () => { G.filter = search.value; paint(); });
  paint();
  gsec.append(h('div', { class: 'g-sh', onclick: () => toggleOpen('graph', gsec) }, chevron(), 'Grafo de commits', h('span', { class: 'n' }, String(graph.commits.length))),
    h('div', { class: 'g-sb' }, graph.commits.length ? [search, rows] : h('div', { class: 'g-empty' }, 'Todavía no hay commits.')));
  sections.push(gsec);

  body.replaceChildren(...sections.filter(Boolean));
  body.scrollTop = scroll;
}

function toggleOpen(key, sec) {
  G.open.has(key) ? G.open.delete(key) : G.open.add(key);
  sec.classList.toggle('closed', !G.open.has(key));
  pref.set('gitOpen', [...G.open]);
}

// Árbol de carpetas: una carpeta con un solo hijo carpeta se junta con él (src/app/core), como VS Code.
function fileTree(s, group, files, mode) {
  const root = { dirs: new Map(), files: [] };
  for (const f of files) {
    const parts = f.path.split('/');
    let node = root;
    for (const p of parts.slice(0, -1)) {
      if (!node.dirs.has(p)) node.dirs.set(p, { dirs: new Map(), files: [] });
      node = node.dirs.get(p);
    }
    node.files.push({ ...f, name: parts.at(-1) });
  }
  const out = [];
  const walk = (node, depth, prefix) => {
    for (const [name, child] of [...node.dirs].sort((a, b) => a[0].localeCompare(b[0]))) {
      let label = name, n = child, path = prefix + name;
      while (n.files.length === 0 && n.dirs.size === 1) { const [k, v] = [...n.dirs][0]; label += '/' + k; path += '/' + k; n = v; }
      const key = group + ':' + path;
      const closed = G.closedDirs.has(key);
      out.push(h('div', { class: 'g-row', style: { paddingLeft: 4 + depth * 12 + 'px' }, title: path,
        onclick: () => { closed ? G.closedDirs.delete(key) : G.closedDirs.add(key); reloadRight(); } },
        h('span', { class: 'tw' }, closed ? '▸' : '▾'), h('span', { class: 'nm dir' }, label)));
      if (!closed) walk(n, depth + 1, path + '/');
    }
    for (const f of node.files.sort((a, b) => a.name.localeCompare(b.name))) out.push(fileRow(s, f, mode, depth));
  };
  walk(root, 0, '');
  return out;
}

function fileRow(s, f, mode, depth) {
  const letter = f.kind === 'untracked' ? 'U' : f.kind === 'conflict' ? 'C' : mode === 'staged' ? f.x : f.y;
  const cls = f.kind === 'untracked' ? 'Q' : letter;
  const isStaged = mode === 'staged';
  const tip = { M: 'Modificado', A: 'Agregado', D: 'Eliminado', R: 'Renombrado', C: 'Conflicto de merge', U: 'Sin seguimiento', T: 'Cambió el tipo' }[letter] || letter;
  return h('div', { class: 'g-row', style: { paddingLeft: 16 + depth * 12 + 'px' }, title: `${f.orig ? f.orig + ' → ' : ''}${f.path}\n${tip}${isStaged ? ' (en stage)' : ''}`,
    onclick: () => showDiff(s, f.path, mode),
    oncontextmenu: e => { e.preventDefault(); menu(e, gitFileMenu(s, f, mode)); },
  }, h('span', { class: 'nm' }, f.name),
    h('span', { class: 'acts' },
      letter !== 'D' ? h('button', { class: 'ib', title: 'Ver archivo', onclick: e => { e.stopPropagation(); showRepoFile(s, f.path); } }, '▤') : null,
      isStaged ? h('button', { class: 'ib', title: 'Sacar de stage', onclick: e => { e.stopPropagation(); G.unstage([f.path]); } }, '−')
        : h('button', { class: 'ib', title: f.kind === 'conflict' ? 'Marcar resuelto (stage)' : 'Agregar a stage', onclick: e => { e.stopPropagation(); G.stage([f.path]); } }, '+')),
    h('span', { class: 'st ' + cls }, letter));
}

function gitFileMenu(s, f, mode) {
  const isStaged = mode === 'staged';
  return [
    { header: f.path },
    { label: 'Ver diff', run: () => showDiff(s, f.path, mode) },
    f.y !== 'D' && f.x !== 'D' ? { label: 'Ver archivo', run: () => showRepoFile(s, f.path) } : null,
    { label: 'Abrir en VS Code', run: () => repoRoot(s).then(r => openExt('vscode', r + '/' + f.path)) },
    '-',
    isStaged ? { label: 'Sacar de stage', run: () => G.unstage([f.path]) } : { label: 'Agregar a stage', run: () => G.stage([f.path]) },
    { label: 'Copiar ruta', run: () => copy(f.path) },
  ];
}
const repoRoot = async s => (await gitApi(s, '')).root;
// Ruta relativa a la carpeta de la sesión (para @menciones), o absoluta si queda afuera.
function relTo(from, to) {
  const a = from.replace(/\/$/, '') + '/';
  return to.startsWith(a) ? to.slice(a.length) : to;
}

// Carriles del grafo: cada carril "espera" un hash. Un commit ocupa el carril que lo esperaba (o uno
// libre), y deja en su lugar a su primer padre; los otros padres (merge) abren o reusan carriles.
function graphLayout(commits) {
  const lanes = [];
  return commits.map(c => {
    let col = lanes.indexOf(c.hash);
    const fromAbove = col >= 0;
    if (col < 0) { col = lanes.indexOf(null); if (col < 0) col = lanes.length; }
    const before = lanes.slice();
    before[col] = fromAbove ? c.hash : null;
    const converge = [];
    for (let i = 0; i < lanes.length; i++) if (i !== col && lanes[i] === c.hash) { converge.push(i); lanes[i] = null; }
    lanes[col] = c.parents[0] || null;
    const merges = [];
    for (const p of c.parents.slice(1)) {
      let k = lanes.indexOf(p);
      if (k < 0) { k = lanes.indexOf(null); if (k < 0) k = lanes.length; lanes[k] = p; }
      merges.push(k);
    }
    while (lanes.length && lanes.at(-1) == null) lanes.pop();
    return { c, col, before, after: lanes.slice(), converge, merges, fromAbove };
  });
}

function graphSvg(row, width) {
  const H = 24, W = 12, X = i => 8 + i * W, mid = H / 2;
  const color = i => LANE_COLORS[i % LANE_COLORS.length];
  let d = '';
  const line = (x1, y1, x2, y2, c) => { d += `<path d="M${x1} ${y1} ${x1 === x2 ? `L${x2} ${y2}` : `C${x1} ${(y1 + y2) / 2} ${x2} ${(y1 + y2) / 2} ${x2} ${y2}`}" stroke="${c}" stroke-width="1.6" fill="none"/>`; };
  row.before.forEach((hsh, i) => { if (hsh && i !== row.col && !row.converge.includes(i)) line(X(i), 0, X(i), H, color(i)); });
  row.converge.forEach(i => line(X(i), 0, X(row.col), mid, color(i)));
  if (row.fromAbove) line(X(row.col), 0, X(row.col), mid, color(row.col));
  if (row.after[row.col]) line(X(row.col), mid, X(row.col), H, color(row.col));
  row.merges.forEach(k => line(X(row.col), mid, X(k), H, color(k)));
  d += `<circle cx="${X(row.col)}" cy="${mid}" r="${row.head ? 4.5 : 3.5}" fill="${row.head ? 'var(--bg)' : color(row.col)}" stroke="${color(row.col)}" stroke-width="${row.head ? 2.2 : 0}"/>`;
  const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  svg.setAttribute('width', width); svg.setAttribute('height', H); svg.innerHTML = d;
  return svg;
}

function graphRows(s, graph, filter) {
  const layout = graphLayout(graph.commits);
  const lanesMax = Math.min(10, Math.max(1, ...layout.map(r => Math.max(r.before.length, r.after.length, r.col + 1))));
  const width = 8 + lanesMax * 12;
  const f = filter.trim().toLowerCase();
  const out = [];
  for (const row of layout) {
    const c = row.c;
    if (f && !(c.subject + ' ' + c.hash + ' ' + c.author + ' ' + c.refs).toLowerCase().includes(f)) continue;
    row.head = c.hash === graph.head;
    const refs = c.refs ? c.refs.split(', ').map(r => {
      const head = r.startsWith('HEAD -> ');
      const name = r.replace('HEAD -> ', '').replace('tag: ', '');
      return h('span', { class: 'ref' + (head ? ' headref' : r.startsWith('tag: ') ? ' tag' : r.includes('/') ? ' remote' : ''), title: r }, name);
    }) : [];
    const el = h('div', { class: 'g-commitrow' + (row.head ? ' head' : '') + (G.detail === c.hash ? ' open' : ''), title: `${c.hash.slice(0, 8)} · ${c.subject}\n${c.author} · ${new Date(c.at * 1000).toLocaleString('es-AR')}`,
      onclick: () => { G.detail = G.detail === c.hash ? null : c.hash; reloadRight(); },
      oncontextmenu: e => { e.preventDefault(); menu(e, commitMenu(s, c)); },
    }, f ? null : graphSvg(row, width), h('div', { class: 'tx', style: f ? { paddingLeft: '8px' } : {} }, ...refs, h('span', { class: 'sub' }, c.subject), h('span', { class: 'who' }, c.author.split(' ')[0] + ' · ' + ago(c.at))));
    out.push(el);
    if (G.detail === c.hash) out.push(commitDetail(s, c));
  }
  if (!out.length) out.push(h('div', { class: 'g-empty' }, 'Ningún commit coincide con el filtro.'));
  return out;
}

function commitDetail(s, c) {
  const box = h('div', { class: 'g-detail' }, h('div', { class: 'meta' }, 'Cargando…'));
  gitApi(s, `/commit?hash=${c.hash}`).then(d => box.replaceChildren(
    h('pre', {}, d.message),
    h('div', { class: 'meta' }, `${c.hash.slice(0, 10)} · ${d.author} · ${d.date}`),
    ...(d.files.length ? d.files.map(f => h('div', { class: 'g-row', title: f.orig ? `${f.orig} → ${f.path}` : f.path, onclick: () => showDiff(s, f.path, 'commitfile', c.hash) },
      h('span', { class: 'nm' }, f.path), h('span', { class: 'st ' + f.status }, f.status)))
      : [h('div', { class: 'meta' }, 'Sin cambios de archivos (commit vacío o de merge).')]),
  )).catch(e => box.replaceChildren(h('div', { class: 'meta' }, String(e.message))));
  return box;
}

function commitMenu(s, c) {
  return [
    { header: c.hash.slice(0, 10) + ' · ' + c.subject },
    { label: 'Ver commit completo', run: () => showCommit(s, c) },
    '-',
    { label: 'Copiar hash', run: () => copy(c.hash) },
    { label: 'Copiar asunto', run: () => copy(c.subject) },
  ];
}
