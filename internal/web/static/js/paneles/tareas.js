'use strict';
// ------------------------------------------------------------------ panel de tareas
// Tareas por workspace. Las etiquetas se escriben en el texto (#revisar) y sirven de filtro.
const tagsOf = text => [...new Set([...text.matchAll(/#([\p{L}\p{N}_-]{1,24})/gu)].map(m => m[1].toLowerCase()))].slice(0, 6);
const wsTasks = wid => S.tasks.filter(t => t.workspace === wid);
const tasksSig = () => wsTasks(activeWs()).map(t => t.id + (t.done ? 1 : 0) + t.text).join('|') + '|' + S.tfilter + '|' + S.ttag;
const patchTask = (id, body) => api('PATCH', '/api/tasks/' + id, body).catch(fail);
async function editTask(t) { const n = await ask('Editar tarea', t.text); if (n) patchTask(t.id, { text: n }); }

function taskText(t) {
  const out = [];
  let last = 0;
  for (const m of t.text.matchAll(/#([\p{L}\p{N}_-]{1,24})/gu)) {
    if (m.index > last) out.push(t.text.slice(last, m.index));
    out.push(h('button', { class: 't-tag', title: 'Filtrar por esta etiqueta', onclick: e => { e.stopPropagation(); S.ttag = m[1].toLowerCase(); reloadRight(); } }, '#' + m[1]));
    last = m.index + m[0].length;
  }
  if (last < t.text.length) out.push(t.text.slice(last));
  return out;
}

function renderTasks(body) {
  const wid = activeWs(), w = wsById(wid);
  if (!w) return;
  const hadFocus = document.activeElement?.id === 'taskInput';
  const draft = hadFocus ? document.activeElement.value : '';
  const all = wsTasks(wid), done = all.filter(t => t.done).length;
  const tags = [...new Set(all.flatMap(t => tagsOf(t.text)))].sort();
  if (S.ttag && !tags.includes(S.ttag)) S.ttag = '';
  let list = all.filter(t => (S.tfilter === 'all' || (S.tfilter === 'done') === t.done) && (!S.ttag || tagsOf(t.text).includes(S.ttag)));
  list = [...list.filter(t => !t.done), ...list.filter(t => t.done)];
  const input = h('input', { class: 't-add', id: 'taskInput', placeholder: 'Agregá una tarea… (#etiqueta)', maxlength: '200', spellcheck: 'false' });
  input.value = draft;
  input.addEventListener('keydown', async e => {
    if (e.key !== 'Enter' || !input.value.trim()) return;
    const text = input.value;
    input.value = '';
    try { await api('POST', '/api/tasks', { workspace: wid, text }); } catch (err) { fail(err); input.value = text; }
  });
  body.replaceChildren(
    h('div', { class: 't-head' }, icon(ICONS.tasks), 'Tareas', h('span', { class: 'grow' }), h('span', { class: 't-wsn', style: { color: w.color } }, '■ ' + w.name)),
    h('div', { class: 't-prog' }, h('div', { class: 't-bar' }, h('i', { style: { width: (all.length ? Math.round(100 * done / all.length) : 0) + '%' } })), h('span', {}, `${done} / ${all.length}`)),
    // Tres estados excluyentes: control segmentado. Las etiquetas son una lista abierta: selector.
    h('div', { class: 't-filters' },
      h('div', { class: 'nseg', role: 'group', 'aria-label': 'Mostrar tareas' }, ...[['all', 'Todas'], ['active', 'Activas'], ['done', 'Completadas']].map(([k, l]) =>
        h('button', { type: 'button', class: S.tfilter === k ? 'on' : '', 'aria-pressed': String(S.tfilter === k), onclick: () => { S.tfilter = k; pref.set('tfilter', k); reloadRight(); } }, l))),
      tags.length ? h('select', { 'aria-label': 'Filtrar por etiqueta', onchange: e => { S.ttag = e.target.value; reloadRight(); } },
        h('option', { value: '' }, 'Todas las etiquetas'), ...tags.map(g => h('option', { value: g, selected: S.ttag === g }, '#' + g))) : null),
    input,
    list.length ? h('div', { class: 't-list' }, list.map(t => h('div', { class: 't-row' + (t.done ? ' done' : '') },
      h('input', { type: 'checkbox', checked: t.done, onchange: e => patchTask(t.id, { done: e.target.checked }) }),
      h('span', { class: 't-tx', title: 'Doble clic para editar', ondblclick: () => editTask(t) }, taskText(t)),
      sessionById(S.sel)?.kind === 'claude' ? h('button', { class: 'ib t-del', title: 'Escribirla en la sesión activa (no la envía)', onclick: () => typeInto(S.sel, t.text.replace(/\s*#[\p{L}\p{N}_-]+/gu, '').trim() + ' ') }, '↵') : null,
      h('button', { class: 'ib t-del', title: 'Borrar la tarea', 'aria-label': 'Borrar la tarea ' + t.text, onclick: () => delTask(t, wid) }, '×'))))
      : h('div', { class: 't-empty' }, icon(ICONS.tasks), h('b', {}, all.length ? 'Nada con este filtro' : 'No hay nada en tu lista'),
        h('span', {}, all.length ? 'Cambiá el filtro o la etiqueta.' : 'Agregá una tarea y mantenela a la vista mientras trabajás.')));
  if (hadFocus) input.focus();
}

// Borrar es inmediato pero se puede deshacer desde el aviso: pedir confirmación por cada tilde molesta más de lo que protege.
async function delTask(t, wid) {
  try { await api('DELETE', '/api/tasks/' + t.id); } catch (e) { return fail(e); }
  toast('Tarea borrada · clic para deshacer', 'var(--accent)', async () => {
    try { const n = await api('POST', '/api/tasks', { workspace: wid, text: t.text }); if (t.done && n?.id) await patchTask(n.id, { done: true }); } catch (e) { fail(e); }
  });
}

function renderNotes(body) {
  const w = wsById(activeWs());
  if (!w) return;
  const ta = h('textarea', { class: 'notes', placeholder: `Notas libres de «${w.name}».\n\nPara pendientes con casilla usá la pestaña Tareas.\nSe guardan solas.`, spellcheck: 'false' });
  ta.value = w.notes || '';
  ta.addEventListener('input', () => {
    clearTimeout(notesTimer);
    notesTimer = setTimeout(() => { w.notes = ta.value; api('PATCH', `/api/workspaces/${w.id}`, { notes: ta.value }).catch(fail); }, 600);
  });
  body.replaceChildren(ta);
}

function renderInfo(body, s) {
  const p = profile(s.profile);
  body.replaceChildren(h('div', { class: 'rsec' },
    h('div', { class: 'kv' },
      h('div', {}, 'Nombre'), h('div', {}, s.name),
      h('div', {}, 'ID'), h('div', { title: 'Con este id se distinguen sesiones de igual nombre' }, s.id),
      h('div', {}, 'Cuenta'), h('div', { style: { color: p.color } }, p.label || p.name),
      h('div', {}, 'Tipo'), h('div', {}, s.kind === 'shell' ? 'Shell' : 'Claude'),
      h('div', {}, 'Estado'), h('div', {}, stateTxt(s) + (s.detail ? ' — ' + s.detail : '')),
      h('div', {}, 'Agentes'), agentList(s),
      h('div', {}, 'Carpeta'), h('div', {}, s.cwd),
      h('div', {}, 'Modelo'), h('div', {}, s.status?.model || s.model || (s.kind === 'claude' ? 'el de la cuenta' : '—')),
      s.effort ? h('div', {}, 'Esfuerzo') : null, s.effort ? h('div', {}, EFFORT_TXT[s.effort] || s.effort) : null,
      s.status?.context != null ? h('div', {}, 'Contexto') : null, s.status?.context != null ? h('div', {}, s.status.context + '% usado') : null,
      s.claudeSession ? h('div', {}, 'Conversación') : null, s.claudeSession ? h('div', {}, s.claudeSession) : null),
    h('div', { class: 'btnrow' },
      h('button', { class: 'btn', onclick: () => renameSession(s) }, 'Renombrar'),
      h('button', { class: 'btn', onclick: () => restartSession(s) }, 'Reiniciar'),
      h('button', { class: 'btn', onclick: () => reveal(s) }, 'Abrir carpeta'),
      h('button', { class: 'btn danger', onclick: () => closeSession(s) }, 'Cerrar'))));
}
