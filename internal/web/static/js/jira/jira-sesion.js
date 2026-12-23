// Panel de Jira, segunda parte: lo que se hace con una tarjeta. Ver el detalle, abrir una sesión con ella (eligiendo la
// carpeta y leyendo el repo), vincularla a una sesión, la pestaña «Tarjeta» del panel derecho, las dos escrituras en Jira
// (cambiar estado y reasignar, siempre con confirmación) y la lista de novedades. Usa lo de jira.js y del script principal
// (h, S, api, modal, toast, fail, menu, select, refresh, profile, folderField, home, pref, activeWs, sessionById).

const jiraCss2 = document.createElement('style');
jiraCss2.textContent = `
.jchip{flex:none;margin-left:6px;padding:0 5px;border:1px solid var(--accent);border-radius:4px;color:var(--accent);font:600 10px var(--mono)}
.jnew{margin:1px 6px;padding:5px 8px;border-radius:6px;background:var(--warn);color:#0b0e14;font:700 12px var(--sans);cursor:pointer}
.jdlg{display:flex;flex-direction:column;gap:12px;min-width:min(560px,80vw)}
.jdlg .field{display:flex;flex-direction:column;gap:4px}
.jdlg .field>label{font:12px var(--sans);color:var(--mute)}
.jdlg textarea{min-height:170px;resize:vertical;font:12px/1.55 var(--mono)}
.jinfo{border:1px solid var(--line);border-radius:8px;background:var(--panel2);padding:9px 12px;font:12.5px var(--sans);display:flex;flex-direction:column;gap:4px}
.jinfo .ok{color:var(--ok);font-weight:700}.jinfo .warn{color:var(--warn)}.jinfo .bad{color:var(--bad)}
.jinfo .kv{display:flex;gap:10px}.jinfo .kv span:first-child{width:140px;color:var(--mute);flex:none}
.jinfo .kv span:last-child{font-family:var(--mono);font-size:12px;min-width:0;overflow-wrap:anywhere}
.jmode label{display:flex;gap:8px;align-items:flex-start;margin-bottom:6px;font:13px var(--sans);cursor:pointer}
.jmode label.off{opacity:.5;cursor:not-allowed}
.jmode small{display:block;color:var(--mute);font:11.5px var(--sans)}
.jtwo{display:grid;grid-template-columns:1fr 1fr;gap:12px}
.jpeople{max-height:240px;overflow:auto;border:1px solid var(--line);border-radius:8px}
.jp{padding:8px 12px;cursor:pointer;font:13px var(--sans)}.jp:hover{background:var(--hover)}.jp.on{background:var(--sel);font-weight:700}
.modal:has(.jdlg.detail){width:min(1100px,96vw);height:88vh}
.modal:has(.jdlg.detail) .mb{flex:1;min-height:0;overflow:hidden;display:flex}
.modal:has(.jdlg.news){width:min(900px,96vw);height:min(820px,88vh)}
.modal:has(.jdlg.news) .mb{flex:1;min-height:0;overflow:auto}
.jdlg.news{min-width:0}
.modal:has(.jdlg.jopen){width:min(1180px,96vw);max-height:92vh}
.modal:has(.jdlg.jopen) .mb{flex:1;min-height:0;overflow:auto}
.jdlg.jopen{display:grid;grid-template-columns:minmax(0,1fr) minmax(0,1fr);gap:24px;min-width:0;align-items:stretch}
.jdlg.jopen .jcol{display:flex;flex-direction:column;gap:12px;min-width:0}
.jdlg.jopen .field.grow{flex:1;min-height:0}
.jdlg.jopen textarea{flex:1;min-height:440px}
@media (max-width:900px){.jdlg.jopen{grid-template-columns:1fr}}
.jdlg.detail{flex:1;min-width:0;min-height:0}
.jdlg.detail .jinfo{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:6px 28px;flex:none}
.jdlg.detail .jdesc{flex:1;min-height:0;max-height:none;font-size:13.5px;line-height:1.65}
.jdesc{white-space:pre-wrap;max-height:280px;overflow:auto;border:1px solid var(--line);border-radius:8px;background:var(--panel2);padding:10px 12px;font:12.5px/1.55 var(--sans);user-select:text}
.jcardtab{display:flex;flex-direction:column;gap:10px;padding:12px 14px;user-select:text}
.jcardtab .jk{display:flex;gap:8px;align-items:baseline;font:600 12.5px var(--mono);color:var(--accent)}
.jcardtab .jk small{font:11.5px var(--sans);color:var(--ok)}
.jcardtab h4{margin:6px 0 0;font:700 11px var(--sans);letter-spacing:.6px;text-transform:uppercase;color:var(--mute)}
.jcardtab .jt{font:700 14.5px/1.35 var(--sans)}
.jcardtab .jrw{display:flex;flex-wrap:wrap;gap:8px}
.jcardtab .jmeta{display:flex;flex-wrap:wrap;gap:6px 18px;font:600 12.5px var(--sans)}
.jcardtab .jmeta span{display:flex;flex-direction:column;gap:1px}
.jcardtab .jmeta small{font:600 10.5px var(--sans);color:var(--mute);letter-spacing:.4px;text-transform:uppercase}
.jcardtab .jsx:focus-visible{outline-offset:-1px}
.jcardtab .jss{display:flex;flex-direction:column;gap:5px}
.jcardtab .jsx{display:flex;gap:8px;align-items:center;border:1px solid var(--line);border-radius:7px;padding:6px 10px;font:12.5px var(--sans);cursor:pointer}
.jcardtab .jsx.on{border-color:var(--accent);background:var(--sel)}
.jcardtab .jsx small{margin-left:auto;color:var(--mute)}
.jcardtab .jpick{display:flex;flex-direction:column;gap:5px}
.jcardtab .jprojsel{align-self:flex-start;max-width:100%;margin:2px 0 6px}
.jcardtab .jpick .jsx b{font:600 11.5px var(--mono);color:var(--accent)}
.jev{display:flex;gap:10px;align-items:flex-start;padding:8px 10px;border-left:4px solid var(--c);border-radius:6px;background:var(--panel2);margin-bottom:6px;font:13px/1.4 var(--sans)}
.jev.seen{opacity:.55}.jev small{display:block;color:var(--mute);font-size:11.5px}
.jev{cursor:pointer}.jev:hover{background:var(--hover)}
.jev .jk{flex:none;font:700 10.5px var(--sans);letter-spacing:.4px;text-transform:uppercase;padding:2px 7px;border-radius:9px;border:1px solid var(--line);color:var(--mute);margin-top:1px}
.jev .jk.mention{color:var(--warn);border-color:var(--warn)}
.jev .jq{display:block;margin-top:3px;color:var(--fg);font-size:12.5px;white-space:pre-wrap}
.jev .jgo{margin-left:auto;flex:none;align-self:center;font-size:12px;color:var(--accent)}
`;
document.head.append(jiraCss2);

const jiraDetailCache = {};
const jiraAcc = id => jiraAccts.find(a => a.id === id);

// jiraDetail trae la tarjeta completa; se recuerda un par de minutos para no pedirla cada vez que se abre el panel.
async function jiraDetail(accId, key, force) {
  const k = accId + ':' + key, c = jiraDetailCache[k];
  if (c && !force && Date.now() - c.at < 120000) return c.d;
  const d = await api('GET', `/api/jira/accounts/${accId}/issues/${key}`);
  jiraDetailCache[k] = { at: Date.now(), d };
  return d;
}
const jiraForget = (accId, key) => delete jiraDetailCache[accId + ':' + key];

// ------------------------------------------------------------------ menú de una tarjeta
function jiraCardMenu(e, a, i) {
  const cur = sessionById(S.sel);
  menu(e, [{ header: i.key },
    { label: 'Abrir sesión con esta tarjeta…', run: () => jiraOpenDialog(a, i.key) },
    { label: 'Vincular a la sesión actual', disabled: !cur, run: () => jiraLink(cur, a.id, i.key) },
    { label: 'Ver detalle', run: () => jiraDetailDialog(a, i.key) },
    { label: 'Cambiar estado…', run: () => jiraTransitionDialog(a, i.key) },
    { label: 'Reasignar…', run: () => jiraAssignDialog(a, i.key) },
    { label: 'Copiar clave', run: () => navigator.clipboard?.writeText(i.key).then(() => toast('Clave copiada', 'var(--ok)')) },
    { label: 'Abrir en Jira', run: () => openUrl(i.url) }]);
}

async function jiraLink(s, accId, key) {
  try { await api('PUT', `/api/sessions/${s.id}/jira`, { account: accId, key }); toast(`${key} vinculada a ${s.name}`, 'var(--ok)'); await refresh(); reloadRight(); } catch (e) { fail(e); }
}
async function jiraUnlink(s) {
  try { await api('DELETE', `/api/sessions/${s.id}/jira`); await refresh(); reloadRight(); } catch (e) { fail(e); }
}

// ------------------------------------------------------------------ detalle
async function jiraDetailDialog(a, key) {
  let d;
  try { d = await jiraDetail(a.id, key, true); } catch (e) { fail(e); return; }
  const kv = (k, v) => v ? h('div', { class: 'kv' }, h('span', {}, k), h('span', {}, v)) : null;
  const body = h('div', { class: 'jdlg detail' },
    h('div', { class: 'jinfo' }, kv('Estado', d.status), kv('Último cambio de estado', d.statusChanged ? `${jiraAgo(d.statusChanged)} · ${new Date(d.statusChanged).toLocaleString('es-AR')}` : 'sin dato'), kv('Asignada a', d.assignee || 'nadie'), kv('Prioridad', d.priority), kv('Tipo', d.type), kv('Proyecto', `${d.project} · ${d.projectName}`), kv('Etiquetas', (d.labels || []).join(', '))),
    h('div', { class: 'jdesc' }, d.description || 'Sin descripción.'));
  const ok = await modal(`${d.key} · ${d.summary}`, [body], 'Abrir sesión con esta tarjeta…', () => true);
  if (ok) jiraOpenDialog(a, key);
}

// ------------------------------------------------------------------ escribir en Jira (siempre con confirmación)
// preferCat: si se llega arrastrando a una columna, solo se ofrecen los cambios que terminan en esa columna.
// preferTo: si se suelta en la columna de un estado, se ofrecen solo los cambios que llevan a ese estado.
async function jiraTransitionDialog(a, key, preferCat, preferTo) {
  let list;
  try { list = await api('GET', `/api/jira/accounts/${a.id}/issues/${key}/transitions`); } catch (e) { fail(e); return false; }
  const cands = preferTo ? list.filter(t => t.to === preferTo) : preferCat ? list.filter(t => t.category === preferCat) : list;
  if (!cands.length) { toast(preferCat || preferTo ? `Jira no permite pasar ${key} a esa columna desde su estado actual` : 'Jira no ofrece cambios de estado para esta tarjeta', 'var(--warn)'); return false; }
  const sel = h('select', {}, cands.map(t => h('option', { value: t.id }, `${t.name} → ${t.to}`)));
  const ok = await modal(`Cambiar el estado de ${key}`,
    [h('div', { class: 'jdlg' }, h('div', { class: 'field' }, h('label', {}, 'Pasar a'), sel), h('div', { class: 'minfo' }, 'Esto cambia la tarjeta en Jira, a tu nombre. No se puede deshacer desde acá.'))],
    'Cambiar en Jira', async () => {
      try { await api('POST', `/api/jira/accounts/${a.id}/issues/${key}/transition`, { transition: sel.value, confirm: true }); return true; } catch (e) { fail(e); return undefined; }
    });
  if (ok) { toast(`${key} actualizada en Jira`, 'var(--ok)'); jiraForget(a.id, key); jiraListRefresh(a); await jiraLoad(a.id, true); reloadRight(); }
  return !!ok;
}

async function jiraAssignDialog(a, key) {
  let chosen = null, people = [], tm;
  const q = h('input', { placeholder: 'Buscar por nombre', spellcheck: 'false' });
  const list = h('div', { class: 'jpeople' });
  const paint = () => list.replaceChildren(...(people.length ? people.map(p => h('div', { class: 'jp' + (chosen?.accountId === p.accountId ? ' on' : ''), onclick: () => { chosen = p; paint(); } }, p.name))
    : [h('div', { class: 'jp', style: { color: 'var(--mute)' } }, 'Sin resultados')]));
  const load = async () => {
    try { people = await api('GET', `/api/jira/accounts/${a.id}/issues/${key}/assignees?q=${encodeURIComponent(q.value.trim())}`); } catch (e) { fail(e); people = []; }
    paint();
  };
  q.addEventListener('input', () => { clearTimeout(tm); tm = setTimeout(load, 300); });
  load();
  const ok = await modal(`Reasignar ${key}`, [h('div', { class: 'jdlg' }, h('div', { class: 'field' }, h('label', {}, 'Nueva persona asignada'), q), list,
    h('div', { class: 'minfo' }, 'Esto cambia la tarjeta en Jira, a tu nombre.'))], 'Reasignar en Jira', async () => {
    if (!chosen) { toast('Elegí una persona', 'var(--bad)'); return undefined; }
    try { await api('POST', `/api/jira/accounts/${a.id}/issues/${key}/assign`, { accountId: chosen.accountId, confirm: true }); return chosen.name; } catch (e) { fail(e); return undefined; }
  });
  if (ok) { toast(`${key} reasignada a ${ok}`, 'var(--ok)'); jiraForget(a.id, key); jiraListRefresh(a); await jiraLoad(a.id, true); reloadRight(); }
}

// ------------------------------------------------------------------ abrir sesión con una tarjeta
async function jiraOpenDialog(a, key) {
  // Si se abrió desde la lista de novedades, esa lista ya cumplió: se cierra al instante, sin marcar nada como visto.
  document.querySelectorAll('.veil:has(.jdlg.news)').forEach(x => x._cancel?.());
  let d;
  try { d = await jiraDetail(a.id, key, true); } catch (e) { fail(e); return; }
  const cur = sessionById(S.sel);
  const dirKey = `jiraDir:${a.id}:${key.split('-')[0]}`;
  // La carpeta se elige con el mismo selector de «nueva sesión» (escribir, tocar una reciente o navegar). Se recuerda la
  // última que se usó con este proyecto de Jira, solo como punto de partida: el mapa proyecto → carpeta no existe.
  const folder = folderField(pref.get(dirKey, '') || cur?.cwd || S.settings.defaultCwd || '');
  const info = h('div', { class: 'jinfo' });
  const modeBox = h('div', { class: 'jmode' });
  const branch = h('input', { value: d.branch, spellcheck: 'false' });
  const base = h('input', { spellcheck: 'false', placeholder: 'rama de la que sale' });
  const branchRow = h('div', { class: 'jtwo' }, h('div', { class: 'field' }, h('label', {}, 'Nombre de la rama'), branch), h('div', { class: 'field' }, h('label', {}, 'Sale de'), base));
  const prof = h('select', {}, S.profiles.map(p => h('option', { value: p.name, selected: p.name === (cur?.profile || S.profiles[0]?.name) }, p.label || p.name)));
  const name = h('input', { value: `${key} · ${d.summary}`.slice(0, 60) });
  const prompt = h('textarea', { spellcheck: 'false' }, d.prompt);
  let ri = null, last = null, mode = 'suggest', touchedBase = false;
  base.addEventListener('input', () => { touchedBase = true; });

  const paintInfo = () => {
    if (ri === 'loading') { info.replaceChildren(h('div', {}, '⏳ Leyendo la carpeta…')); return; }
    if (!ri || !ri.exists) { info.replaceChildren(h('div', { class: 'bad' }, 'La carpeta no existe todavía.')); return; }
    if (!ri.isGit) { info.replaceChildren(h('div', { class: 'warn' }, 'No es un repositorio git: la sesión abre igual, sin rama.')); return; }
    const kv = (k, v, cls) => h('div', { class: 'kv' }, h('span', {}, k), h('span', { class: cls || '' }, v));
    info.replaceChildren(h('div', { class: 'ok' }, '✓ Repositorio git leído'), kv('Origen', ri.origin || 'sin remoto'), kv('Rama actual', ri.branch + (ri.detached ? ' (sin rama)' : '')),
      kv('Cambios sin guardar', String(ri.dirty), ri.dirty ? 'bad' : 'ok'), kv('Rama base', ri.base || 'no se detectó'));
  };
  const paintMode = () => {
    const git = ri && ri.isGit, dirty = git && ri.dirty > 0;
    const opt = (v, title, sub, off) => h('label', { class: off ? 'off' : '' }, h('input', { type: 'radio', name: 'jmode', checked: mode === v, disabled: off ? true : null, onchange: () => { mode = v; paintMode(); } }),
      h('span', {}, h('b', {}, title), h('small', {}, sub)));
    modeBox.replaceChildren(
      opt('suggest', 'Solo sugerir la rama a Claude', d.branch, false),
      opt('create', `Crearla desde ${base.value || ri?.base || 'la rama actual'} al abrir`, !git ? 'Hace falta un repositorio git.' : dirty ? 'Bloqueado: hay cambios sin guardar.' : 'Hace un git switch -c antes de arrancar.', !git || dirty),
      opt('stay', 'Seguir en la rama actual', git ? ri.branch : 'Hace falta un repositorio git.', !git));
    branchRow.style.display = mode === 'create' ? '' : 'none';
  };
  const inspect = async () => {
    const v = folder.input.value.trim();
    if (v === last) return;
    last = v; ri = 'loading'; paintInfo();
    let r;
    try { r = await api('GET', '/api/inspect?cwd=' + encodeURIComponent(v)); } catch { r = { exists: false }; }
    if (folder.input.value.trim() !== v) return; // cambió de carpeta mientras leía
    ri = r;
    if (r.isGit && !touchedBase) base.value = r.base || '';
    if (mode === 'create' && (!r.isGit || r.dirty)) mode = 'suggest';
    if (r.isGit && r.branch && r.branch.includes(key)) mode = 'stay'; // ya está parado en la rama de esta tarjeta
    paintInfo(); paintMode();
  };
  const timer = setInterval(inspect, 400); // la lista de carpetas cambia el valor sin disparar «input»
  inspect(); paintMode();

  // Dos columnas: a la izquierda dónde y con qué rama; a la derecha el primer mensaje, que es lo más largo.
  const body = h('div', { class: 'jdlg jopen' },
    h('div', { class: 'jcol' },
      h('div', { class: 'field' }, h('label', {}, 'Carpeta del repo'), folder.input, folder.dirs), info,
      h('div', { class: 'field' }, h('label', {}, 'Rama de trabajo'), modeBox), branchRow,
      h('div', { class: 'jtwo' }, h('div', { class: 'field' }, h('label', {}, 'Cuenta de Claude'), prof), h('div', { class: 'field' }, h('label', {}, 'Nombre de la sesión'), name))),
    h('div', { class: 'jcol grow' }, h('div', { class: 'field grow' }, h('label', {}, 'Primer mensaje (editable)'), prompt)));
  const v = await modal(`Abrir sesión con ${key}`, [body], 'Abrir sesión', async () => {
    const cwd = folder.input.value.trim();
    if (!cwd) { toast('Falta la carpeta', 'var(--bad)'); return undefined; }
    if (ri === 'loading') { toast('Esperá a que lea la carpeta', 'var(--warn)'); return undefined; }
    try {
      const s = await api('POST', '/api/jira/open', { account: a.id, key, cwd, profile: prof.value, name: name.value.trim(), workspace: activeWs(), prompt: prompt.value,
        createBranch: mode === 'create', branch: branch.value.trim(), base: base.value.trim() });
      pref.set(dirKey, cwd);
      return s;
    } catch (e) { fail(e); return undefined; }
  });
  clearInterval(timer);
  if (v) { await refresh(); select(v.id); }
}

// ------------------------------------------------------------------ pestaña «Tarjeta» del panel derecho
async function renderJiraCard(body, s, stale) {
  if (!jiraAccts.length) {
    body.replaceChildren(h('div', { class: 'jcardtab' }, h('div', { class: 'muted' }, 'Conectá una cuenta de Jira para vincular tarjetas.'), h('div', {}, h('button', { class: 'primary', onclick: () => settingsDialog('jira') }, 'Conectar Jira…'))));
    return;
  }
  if (!s.jira) { renderJiraPick(body, s); return; }
  const a = jiraAcc(s.jira.account);
  if (!a) { body.replaceChildren(h('div', { class: 'jcardtab' }, h('div', { class: 'muted' }, 'La cuenta de esta tarjeta ya no existe.'), h('button', { class: 'btn', onclick: () => jiraUnlink(s) }, 'Desvincular'))); return; }
  body.replaceChildren(h('div', { class: 'jcardtab muted' }, 'Cargando la tarjeta…'));
  let d;
  try { d = await jiraDetail(a.id, s.jira.key); } catch (e) {
    if (stale()) return;
    body.replaceChildren(h('div', { class: 'jcardtab' }, h('div', { style: { color: 'var(--bad)' } }, String(e.message || e)), h('div', { class: 'jrw' },
      h('button', { class: 'btn', onclick: reloadRight }, 'Reintentar'), h('button', { class: 'btn', onclick: () => jiraUnlink(s) }, 'Desvincular'))));
    return;
  }
  if (stale()) return;
  const sess = S.sessions.filter(x => x.jira && x.jira.account === a.id && x.jira.key === d.key);
  body.replaceChildren(h('div', { class: 'jcardtab' },
    h('div', { class: 'jk' }, d.key, h('small', {}, '● vinculada a esta sesión')),
    h('div', { class: 'jt' }, d.summary),
    h('div', { class: 'jmeta' }, h('span', {}, h('small', {}, 'Estado'), d.status), h('span', {}, h('small', {}, 'Asignada'), d.assignee || 'sin asignar'), d.priority ? h('span', {}, h('small', {}, 'Prioridad'), d.priority) : null),
    h('h4', {}, 'Historia'), h('div', { class: 'jdesc' }, d.description || 'Sin descripción.'),
    h('h4', {}, `Sesiones de esta tarjeta · ${sess.length}`),
    h('div', { class: 'jss' }, ...sess.map(x => h('div', { class: 'jsx' + (x.id === s.id ? ' on' : ''), role: 'button', tabindex: '0', onkeydown: e => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); select(x.id); } }, onclick: () => select(x.id) }, h('i', { class: 'dot ' + x.state }), x.name, h('small', {}, home(x.cwd))))),
    h('div', { class: 'jrw' },
      h('button', { class: 'primary', onclick: () => jiraOpenDialog(a, d.key) }, '+ Otra sesión con esta tarjeta'),
      h('button', { class: 'btn', onclick: () => jiraTransitionDialog(a, d.key) }, 'Cambiar estado…'),
      h('button', { class: 'btn', onclick: () => jiraAssignDialog(a, d.key) }, 'Reasignar…'),
      // Lo de uso ocasional va en un menú: seis botones juntos no dejaban ver cuál era la acción principal.
      h('button', { class: 'btn', 'aria-haspopup': 'menu', onclick: e => { const r = e.currentTarget.getBoundingClientRect(); menu({ clientX: r.left, clientY: r.bottom + 4 }, [
        { label: 'Abrir en Jira', run: () => openUrl(d.url) },
        { label: 'Ver tablero', run: () => { jiraSel = a.id; jiraRender(); } },
        '-',
        { label: 'Desvincular', danger: true, run: () => jiraUnlink(s) }]); } }, 'Más ▾'))));
}

// Sin tarjeta: se sugiere la que figura en el nombre de la sesión y se ofrecen las tuyas que siguen activas, solo de las cuentas
// asignadas al workspace de la sesión (la pestaña ni se activa si no tiene ninguna). Nada se deduce de otras sesiones.
function renderJiraPick(body, s) {
  const all = jiraAcctsOf(s.workspace).flatMap(a => (jiraData[a.id]?.issues || []).filter(i => i.category !== 'done').map(i => ({ a, i })));
  const hit = (s.name.match(/[A-Z][A-Z0-9_]+-\d+/) || [])[0];
  const guess = hit && all.find(x => x.i.key === hit);
  const row = ({ a, i }) => h('div', { class: 'jsx', role: 'button', tabindex: '0', onkeydown: e => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); jiraLink(s, a.id, i.key); } }, onclick: () => jiraLink(s, a.id, i.key) }, h('b', {}, i.key), h('span', {}, i.summary), h('small', {}, a.name));
  body.replaceChildren(h('div', { class: 'jcardtab' },
    h('div', { class: 'jt' }, 'Sin tarjeta vinculada'),
    guess ? h('div', { class: 'jpick' }, h('h4', {}, '¿Es esta?'), row(guess)) : null,
    h('div', { class: 'jpick' }, ...(all.length ? all.slice(0, 12).map(row) : [h('div', { class: 'muted' }, 'No hay tarjetas activas cargadas todavía.')]))));
}

// ------------------------------------------------------------------ novedades
let jiraEv = { events: [], unseen: 0 };

async function jiraEventsRefresh() {
  let r;
  try { r = await api('GET', '/api/jira/events'); } catch { return; }
  const had = new Set(jiraEv.events.map(e => e.id));
  const fresh = r.events.filter(e => !e.seen && !had.has(e.id));
  const first = !jiraEv.events.length && !jiraEv._loaded;
  jiraEv = { ...r, _loaded: true };
  if (!first) for (const e of fresh.slice(0, 3)) toast(`${e.accountName}: ${jiraEvText(e)}`, 'var(--warn)', () => jiraEventsDialog());
  if (fresh.length) for (const a of jiraAccts) if (fresh.some(e => e.account === a.id)) jiraLoad(a.id); // el tablero ve lo nuevo
  jiraRender();
}

const JKIND = { assigned: 'Asignada', status: 'Estado', removed: 'Quitada', mention: 'Mención' };
const jiraEvText = e => e.kind === 'mention' ? `${e.from || 'Alguien'} te mencionó en ${e.key} · ${e.summary}` : e.kind === 'status' ? `${e.key} pasó de «${e.from}» a «${e.to}»` : e.kind === 'removed' ? `te sacaron ${e.key}` : `te asignaron ${e.key} · ${e.summary}`;

// Cada novedad se puede abrir: clic = ver la tarjeta (su detalle, sin salir de la app), clic derecho = el resto
// (abrir sesión, abrir en Jira, copiar la clave). Al abrirla queda marcada como vista.
const jiraSeen = ids => api('POST', '/api/jira/events/seen', { ids }).then(jiraEventsRefresh, fail);

function jiraEventMenu(ev, e) {
  const a = jiraAccts.find(x => x.id === e.account);
  if (!a) return;
  menu(ev, [{ header: e.key },
    { label: 'Ver tarjeta', run: () => { jiraSeen([e.id]); jiraDetailDialog(a, e.key); } },
    { label: 'Abrir sesión con esta tarjeta…', run: () => { jiraSeen([e.id]); jiraOpenDialog(a, e.key); } },
    { label: 'Abrir en Jira', run: () => { jiraSeen([e.id]); openUrl(e.url); } },
    { label: 'Copiar clave', run: () => navigator.clipboard?.writeText(e.key).then(() => toast('Clave copiada', 'var(--ok)')) },
    { label: e.seen ? 'Ya está vista' : 'Marcar como vista', disabled: e.seen, run: () => jiraSeen([e.id]) }]);
}

async function jiraEventsDialog() {
  const row = e => {
    const a = jiraAccts.find(x => x.id === e.account);
    return h('div', { class: 'jev' + (e.seen ? ' seen' : ''), style: { '--c': e.color }, title: 'Clic: ver la tarjeta · clic derecho: más opciones',
      onclick: () => { if (!a) return; if (!e.seen) jiraSeen([e.id]); jiraDetailDialog(a, e.key); },
      oncontextmenu: ev => { ev.preventDefault(); jiraEventMenu(ev, e); } },
      h('span', { class: 'jk ' + e.kind }, JKIND[e.kind] || e.kind),
      h('div', {}, jiraEvText(e), e.kind === 'mention' && e.to ? h('span', { class: 'jq' }, `«${e.to}»`) : null,
        h('small', {}, `${e.accountName} · ${jiraAgo(e.at)}`)),
      h('span', { class: 'jgo' }, 'Ver ›'));
  };
  const list = jiraEv.events.length ? jiraEv.events.map(row) : [h('div', { class: 'muted' }, 'Sin novedades.')];
  const ok = await modal('Novedades de Jira', [h('div', { class: 'jdlg news' }, ...list)], 'Marcar todo como visto', () => true);
  if (ok) { try { await api('POST', '/api/jira/events/seen', { all: true }); } catch (e) { fail(e); } jiraEventsRefresh(); }
}

// jiraEventsSoon agrupa los avisos en vivo del servidor (llegan por cada cambio de cualquier sesión) en una sola consulta.
let jiraEvTimer;
function jiraEventsSoon() {
  if (!jiraAccts.length) return;
  clearTimeout(jiraEvTimer);
  jiraEvTimer = setTimeout(jiraEventsRefresh, 1500);
}

// Tarjeta opcional al crear una sesión nueva: solo la vincula. Para cargar la tarjeta como primer mensaje y crear la rama
// está «Abrir sesión con esta tarjeta» (clic en una tarjeta del Panel de Jira), que lee el repo antes.
function jiraPickField() {
  if (!jiraAccts.length) return { el: h('div'), get: () => null };
  const key = h('input', { placeholder: 'PROY-123', spellcheck: 'false', style: { textTransform: 'uppercase' } });
  const acc = h('select', {}, jiraAccts.map(a => h('option', { value: a.id }, a.name)));
  acc.style.display = jiraAccts.length > 1 ? '' : 'none';
  const el = h('section', { class: 'osec' }, h('h4', {}, 'Tarjeta de Jira', h('small', {}, 'opcional · se vincula a la sesión')),
    h('div', { class: 'ngrid' }, h('div', { class: 'field' }, key), h('div', { class: 'field' }, acc)));
  return { el, get: () => /^[A-Z][A-Z0-9_]+-\d+$/.test(key.value.trim().toUpperCase()) ? { account: acc.value, key: key.value.trim().toUpperCase() } : null };
}
