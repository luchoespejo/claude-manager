'use strict';
// ------------------------------------------------------------------ pull requests (solo lectura)
// Se listan con `gh` desde la PC. Aprobar, comentar o mergear se hace en GitHub: acá se mira qué hay pendiente y qué
// cambia cada uno, sin salir a la web ni al correo. Dos sesiones en la misma carpeta muestran la misma lista.
const prChip = (text, kind, title) => h('span', { class: 'pr-chip ' + (kind || ''), title }, text);
function prChips(p) {
  const checks = { success: ['Checks ok', 'ok'], failure: ['Checks fallan', 'bad'], pending: ['Checks en curso', 'warn'] }[p.checks];
  const review = { approved: ['Aprobado', 'ok'], changes: ['Cambios pedidos', 'bad'], required: ['Falta revisión', 'warn'] }[p.review];
  return h('div', { class: 'pr-chips' },
    p.draft ? prChip('Borrador') : null,
    checks ? prChip(checks[0], checks[1]) : null,
    review ? prChip(review[0], review[1]) : null,
    p.conflicts ? prChip('Conflictos', 'bad', 'No se puede mergear sin resolver conflictos') : null);
}
// `card` es la tarjeta tocada: mientras `gh` trae descripción y diff (puede tardar segundos) se marca como cargando y se
// ignoran los clics repetidos, para que se note que está trabajando y no se pidan dos veces.
async function showPR(s, p, card) {
  if (card?.classList.contains('cargando')) return;
  card?.classList.add('cargando');
  try {
    const d = await api('GET', `/api/sessions/${s.id}/prs/${p.number}`);
    const pr = d.pr;
    const body = pr.body && pr.body.trim()
      ? h('div', { class: 'md pr-body', html: DOMPurify.sanitize(marked.parse(pr.body)) })
      : h('div', { class: 'pr-body muted' }, 'Sin descripción.');
    const diff = d.diffError ? h('div', { class: 'mb muted' }, 'No se pudo traer el diff: ' + d.diffError)
      : d.diff.trim() ? diffPre(d.diff) : h('div', { class: 'mb muted' }, 'Sin diferencias de texto.');
    viewer(`#${pr.number} · ${pr.title}`, h('div', { class: 'pbscroll' }, body, diff),
      [['Abrir en GitHub', 'link', () => openUrl(pr.url)], ['Copiar link', 'copy', () => copy(pr.url)]]);
  } catch (e) { fail(e); } finally { card?.classList.remove('cargando'); }
}
// Con la lista alcanza para ir directo a GitHub sin esperar el detalle: abrir o copiar el link del PR.
const prMenu = p => [{ label: 'Abrir URL en el navegador', run: () => openUrl(p.url) }, { label: 'Copiar URL del PR', run: () => copy(p.url) }];
async function renderPRs(body, s, stale, refresh) {
  if (!body.firstChild || body.dataset.prs !== s.id) body.replaceChildren(h('div', { class: 'g-empty' }, 'Buscando pull requests…'));
  body.dataset.prs = s.id;
  let d;
  try { d = await api('GET', `/api/sessions/${s.id}/prs${refresh ? '?refresh=1' : ''}`); } catch (e) { if (!stale()) body.replaceChildren(h('div', { class: 'g-empty' }, String(e.message))); return; }
  if (stale()) return;
  if (!d.repo) { body.replaceChildren(h('div', { class: 'g-empty' }, 'Esta carpeta no es un repositorio git, así que no tiene pull requests.')); return; }
  const head = h('div', { class: 'pr-head' }, h('span', { class: 'grow' }, `Abiertos · ${d.prs.length}`),
    ib('Volver a consultar GitHub', 'refresh', () => renderPRs(body, s, stale, true)));
  if (d.error) { body.replaceChildren(head, h('div', { class: 'g-empty' }, d.error)); return; }
  if (!d.prs.length) { body.replaceChildren(head, h('div', { class: 'g-empty' }, 'No hay pull requests abiertos en este repositorio.')); return; }
  body.replaceChildren(head, ...d.prs.map(p => h('div', { class: 'pr-card', title: p.title, onclick: e => showPR(s, p, e.currentTarget), oncontextmenu: e => { e.preventDefault(); menu(e, prMenu(p)); } },
    h('div', { class: 'pr-t' }, h('i', {}, '#' + p.number), h('span', {}, p.title)),
    h('div', { class: 'pr-m' }, `${p.author} · ${p.head} → ${p.base}`),
    h('div', { class: 'pr-m' }, `+${p.additions} −${p.deletions} · ${p.files} archivo${p.files === 1 ? '' : 's'} · ${ago(Date.parse(p.updated) / 1000)}`),
    prChips(p))));
}
async function showDiff(s, path, mode, hash) {
  try {
    const t = await api('GET', `/api/sessions/${s.id}/git/diff?path=${encodeURIComponent(path)}&mode=${mode || ''}${hash ? '&hash=' + hash : ''}`);
    viewer(hash ? `${path} · ${hash.slice(0, 8)}` : path, t.trim() ? diffPre(t) : h('div', { class: 'mb muted' }, 'Sin diferencias de texto (¿binario o solo permisos?).'));
  } catch (e) { fail(e); }
}
async function showCommit(s, c) {
  try { viewer(`${c.hash.slice(0, 10)} · ${c.subject}`, diffPre(await api('GET', `/api/sessions/${s.id}/git/diff?mode=commit&hash=${c.hash}`))); } catch (e) { fail(e); }
}
function textView(rel, t) {
  return /\.(md|markdown|mdx)$/i.test(rel) ? h('div', { class: 'md', html: DOMPurify.sanitize(marked.parse(t)) }) : h('pre', { class: 'code' }, t);
}
// Tipo de archivo según la extensión: decide qué ofrece el menú y cómo se muestra.
const fileKind = p => /\.(md|markdown|mdx)$/i.test(p) ? 'markdown' : /\.(png|jpe?g|gif|webp|bmp|avif|ico|svg)$/i.test(p) ? 'image'
  : /\.(mp4|m4v|webm|ogv|mov)$/i.test(p) ? 'video' : /\.pdf$/i.test(p) ? 'pdf' : 'text';
const rawUrl = (s, path) => `/api/raw?session=${s.id}&path=${encodeURIComponent(path)}`;
// Contenido de un archivo ya abierto: imagen y video por /api/raw, Markdown y texto por /api/read.
async function docContent(s, path) {
  const kind = fileKind(path);
  if (kind === 'image') return h('div', { class: 'docmedia' }, h('img', { src: rawUrl(s, path), alt: base(path) }));
  if (kind === 'video') return h('div', { class: 'docmedia' }, h('video', { src: rawUrl(s, path), controls: true, preload: 'metadata' }));
  return textView(path, await api('GET', `/api/read?session=${s.id}&path=${encodeURIComponent(path)}`));
}
const docActions = path => [['Abrir en VS Code', 'vscode', () => openExt('vscode', path)], ['Mostrar en la carpeta', 'folder', () => openExt('folder', path)], ['Copiar ruta', 'copy', () => copy(path)]];
// openDoc: 'full' = ventana grande al frente; 'side' = pestaña Visor del panel derecho.
async function openDoc(s, path, mode = 'full') {
  if (mode === 'side') { const d = S.docs.find(x => x.path === path) || { sid: s.id, path }; if (!S.docs.includes(d)) S.docs.push(d); S.doc = d; reloadRight(); return setRtab('doc'); }
  try {
    // Con texto el primer ícono copia el CONTENIDO del archivo (antes solo había «Copiar ruta» y se copiaba el nombre).
    const kind = fileKind(path), texto = kind === 'markdown' || kind === 'text' ? await api('GET', `/api/read?session=${s.id}&path=${encodeURIComponent(path)}`) : null;
    viewer(home(path), texto === null ? await docContent(s, path) : textView(path, texto),
      [...(texto === null ? [] : [['Copiar contenido del archivo', 'copy', () => copy(texto)]]), ...docActions(path)]);
  } catch (e) { fail(e); }
}
// Opciones de un archivo según su tipo (las usan el menú de links y el del panel Archivos).
function docItems(s, path, line) {
  const kind = fileKind(path);
  return [
    kind !== 'pdf' ? { label: kind === 'video' ? 'Reproducir en la app' : 'Abrir en la app', key: 'al frente', run: () => openDoc(s, path) } : null,
    kind === 'markdown' ? { label: 'Abrir en el panel derecho', run: () => openDoc(s, path, 'side') } : null,
    kind === 'text' || kind === 'markdown' ? { label: 'Abrir en VS Code', key: line ? 'en la línea' : '', run: () => openExt('vscode', path, { line }) } : null,
    kind === 'image' || kind === 'video' || kind === 'pdf' ? { label: 'Abrir con la app predeterminada', run: () => openExt('default', path) } : null,
    { label: 'Mostrar en la carpeta', run: () => openExt('folder', path) },
    { label: 'Copiar ruta', run: () => copy(path) },
  ];
}
// showFile: ruta relativa a la carpeta de la sesión. showRepoFile: relativa a la raíz del repo (git).
const showFile = (s, rel) => openDoc(s, s.cwd.replace(/\/$/, '') + '/' + rel);
// Visor del panel derecho: una pestaña por archivo abierto, con actualizar y copiar fuente.
function renderDoc(body, stale) {
  const docs = S.docs.filter(d => sessionById(d.sid)), cur = docs.find(d => d.path === S.doc?.path);
  if (!cur) { body.replaceChildren(h('div', { class: 't-empty' }, icon(ICONS.files), h('b', {}, 'Nada abierto'), h('span', {}, 'Con clic derecho en un archivo Markdown elegí «Abrir en el panel derecho».'))); return; }
  const s = sessionById(cur.sid);
  const close = d => { S.docs = S.docs.filter(x => x.path !== d.path); S.doc = S.docs.at(-1) || null; reloadRight(); };
  const content = h('div', { class: 'muted rsec' }, 'Cargando…');
  const load = () => docContent(s, cur.path).then(c => { if (!stale()) content.replaceWith(h('div', { class: 'docbody' }, c)); }, e => { if (!stale()) content.replaceWith(h('div', { class: 'rsec muted' }, String(e.message))); });
  body.replaceChildren(
    h('div', { class: 'dtabs' }, docs.map(d => h('div', { class: 'dtab' + (d.path === cur.path ? ' on' : ''), title: d.path, onclick: () => { S.doc = d; reloadRight(); } },
      h('span', {}, base(d.path)), h('button', { onclick: e => { e.stopPropagation(); close(d); }, title: 'Cerrar pestaña' }, '×')))),
    h('div', { class: 'path dpath' }, h('span', { class: 'grow', title: cur.path }, home(cur.path)),
      ib('Actualizar', 'refresh', () => reloadRight()),
      ib('Copiar el texto del archivo', 'copy', async () => { try { copy(await api('GET', `/api/read?session=${s.id}&path=${encodeURIComponent(cur.path)}`)); } catch (e) { fail(e); } }),
      ...docActions(cur.path).slice(0, 2).map(([t, ic, fn]) => ib(t, ic, fn))),
    content);
  load();
}
async function showRepoFile(s, rel) {
  try {
    const t = await api('GET', `/api/sessions/${s.id}/git/file?path=${encodeURIComponent(rel)}`);
    viewer(rel, textView(rel, t), [['Copiar contenido del archivo', 'copy', () => copy(t)]]);
  } catch (e) { fail(e); }
}
