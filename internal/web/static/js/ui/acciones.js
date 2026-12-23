'use strict';
// ------------------------------------------------------------------ acciones
function patchWs(id, body) { const w = wsById(id); if (w) Object.assign(w, body); renderTree(); return api('PATCH', `/api/workspaces/${id}`, body).catch(fail); }
async function swapWs(i, j) {
  // El orden guardado puede venir repetido: se renumera la lista entera.
  const list = [...S.workspaces];
  [list[i], list[j]] = [list[j], list[i]];
  await Promise.all(list.map((w, k) => api('PATCH', `/api/workspaces/${w.id}`, { order: k + 1 }))).catch(fail);
}
async function moveSession(id, wsId) { await api('PATCH', `/api/sessions/${id}`, { workspace: wsId }).catch(fail); if (id === S.sel) pref.set('ws', wsId); }
async function newWorkspace() {
  const name = await ask('Nuevo workspace', '', 'Ej.: Trabajo, Personal, Clientes');
  if (!name) return null;
  try { return await api('POST', '/api/workspaces', { name, color: COLORS[S.workspaces.length % COLORS.length] }); } catch (e) { fail(e); return null; }
}
async function createSession(body) {
  const link = body._jira; delete body._jira; // la tarjeta no va en el pedido: se vincula después, por la ruta de la PC
  try { const s = await api('POST', '/api/sessions', body);
    if (link) await api('PUT', `/api/sessions/${s.id}/jira`, link).catch(fail); S.sel = s.id; pref.set('sel', s.id); pref.set('ws', s.workspace); await refresh(); select(s.id); } catch (e) { fail(e); }
}
async function renameSession(s) { const n = await ask('Renombrar sesión', s.name); if (n) api('PATCH', `/api/sessions/${s.id}`, { name: n }).catch(fail); }
async function forkSession(s) {
  try { const n = await api('POST', `/api/sessions/${s.id}/fork`); await refresh(); select(n.id); toast('Conversación bifurcada: la original sigue en su sesión', 'var(--ok)'); } catch (e) { fail(e); }
}
async function restartSession(s) {
  // Se cierra el WebSocket: al reconectar llega la pantalla limpia del proceso nuevo.
  try { await api('POST', `/api/sessions/${s.id}/restart`); T.get(s.id)?.ws?.close(); } catch (e) { fail(e); }
}
// Al cerrar una sesión con worktree se pregunta si se borra también. Mira antes si hay cambios sin commitear o commits sin
// subir: con algo pendiente el botón avisa que se pierde. Devuelve null (cancelar), 'keep' o {remove, force}.
async function worktreeChoice(s) {
  let e;
  try { e = await api('GET', `/api/sessions/${s.id}/worktree`); } catch { return 'keep'; }
  if (!e.exists) return 'keep'; // la carpeta ya no está: no hay nada que borrar
  let keep = false;
  const warn = e.pending ? h('div', { style: { color: 'var(--bad)', marginTop: '8px' } }, `Tiene ${e.dirty} archivo(s) con cambios sin commitear y ${e.unpushed} commit(s) sin subir: borrarlo los pierde.`) : h('div', { class: 'muted', style: { marginTop: '8px' } }, 'No tiene cambios sin commitear ni commits sin subir.');
  const keepBtn = h('button', { class: 'btn', onclick: ev => { keep = true; ev.target.closest('.veil').querySelector('.mf .primary').click(); } }, 'Cerrar y dejar el worktree');
  const r = await modal('Worktree de la sesión', [h('div', {}, `«${s.name}» trabaja en su propio worktree (rama ${e.branch}) en:`, h('div', { class: 'muted', style: { wordBreak: 'break-all' } }, s.worktree.path), warn, h('div', { style: { marginTop: '12px' } }, keepBtn))],
    e.pending ? 'Cerrar y borrar igual' : 'Cerrar y borrar el worktree', () => keep ? 'keep' : 'remove', { danger: e.pending });
  return r === 'remove' ? { force: !!e.pending } : r;
}
async function closeSession(s) {
  if (s.alive && !(await confirmBox(`¿Cerrar «${s.name}»? Se corta el proceso de la terminal.`, 'Cerrar sesión', { danger: true }))) return;
  let wt = '';
  if (s.worktree) {
    const c = await worktreeChoice(s);
    if (c === null) return;
    if (c !== 'keep') wt = '&worktree=remove' + (c.force ? '&worktreeForce=1' : '');
  }
  const del = force => api('DELETE', `/api/sessions/${s.id}?${force ? 'force=1' : 'force=0'}${wt}`);
  let res;
  try { res = await del(false); }
  catch (e) {
    // Un orquestador con cambios sin aplicar pide confirmar: cerrarlo descarta el run.
    if (!String(e.message).includes('sin aplicar') || !(await confirmBox(e.message + '. ¿Cerrar igual y descartarlos?', 'Cerrar y descartar', { danger: true }))) { if (!String(e.message).includes('sin aplicar')) fail(e); return; }
    try { res = await del(true); } catch (e2) { fail(e2); return; }
  }
  dropTerm(s.id); if (S.sel === s.id) S.sel = null;
  if (res?.worktree === 'removed') toast(res.note || 'Sesión cerrada y worktree borrado', 'var(--ok)');
  else if (res?.worktree === 'kept') fail(new Error('Se cerró la sesión pero el worktree quedó: ' + res.error));
}
const reveal = s => api('POST', `/api/sessions/${s.id}/reveal`).catch(fail);
function setRtab(t) { S.rtab = t; pref.set('rtab', t); document.body.classList.remove('noright'); pref.set('noright', false); renderTop(); renderRight(); requestAnimationFrame(() => T.forEach(fitTerm)); }
