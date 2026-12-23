'use strict';
// ------------------------------------------------------------------ panel derecho
let rightReq = 0;
function renderRight() {
  const s = sessionById(S.sel);
  if (jiraShownWs !== activeWs()) jiraRender(); // el Panel de Jira sigue al workspace
  // La pestaña de Jira solo se activa si el workspace de la sesión tiene una cuenta de Jira asignada (Ajustes › Cuentas de Jira).
  // Si no, queda desactivada, y si estaba abierta se muestra la ficha de la sesión (sin cambiar la pestaña guardada).
  const jiraOff = !s || !jiraAcctsOf(s.workspace).length;
  const tab = S.rtab === 'jira' && jiraOff ? 'info' : S.rtab;
  for (const b of $('#rtabs').children) {
    b.classList.toggle('on', b.dataset.t === tab);
    if (b.dataset.t === 'jira') {
      b.disabled = jiraOff;
      b.title = jiraOff ? 'Tarjeta de Jira: este workspace no tiene una cuenta de Jira asignada' : 'Tarjeta de Jira';
      b.setAttribute('aria-label', b.title);
    }
  }
  if (document.body.classList.contains('noright')) return;
  const body = $('#rbody');
  // Notas sigue al workspace; el resto, a la sesión. Un cambio de estado no rearma el panel
  // (salvo la ficha de la sesión, que lo muestra).
  const key = `${tab}:${tab === 'notes' || tab === 'tasks' ? activeWs() : S.sel}${tab === 'info' && s ? ':' + s.state + s.name + (s.status?.model || '') + (s.agents || []).length : ''}${tab === 'tasks' ? ':' + tasksSig() : ''}${tab === 'jira' && s ? ':' + (s.jira ? s.jira.account + s.jira.key : '-') + jiraAccts.length : ''}${tab === 'doc' ? ':' + (S.doc?.path || '') : ''}`;
  if (body.dataset.key === key) return;
  body.dataset.key = key;
  const req = ++rightReq;
  const stale = () => req !== rightReq;
  if (tab !== 'git') delete body.dataset.git;
  if (tab === 'notes') return renderNotes(body);
  if (tab === 'tasks') return renderTasks(body);
  if (tab === 'doc') return renderDoc(body, stale);
  if (!s) { body.replaceChildren(h('div', { class: 'rsec muted' }, 'Elegí una sesión.')); return; }
  if (tab === 'git') renderGit(body, s, stale);
  else if (tab === 'prs') renderPRs(body, s, stale);
  else if (tab === 'jira') renderJiraCard(body, s, stale);
  else if (tab === 'files') renderFiles(body, s, F.sid === s.id ? F.path : '.', stale);
  else renderInfo(body, s);
}
const reloadRight = () => { $('#rbody').dataset.key = ''; renderRight(); };
