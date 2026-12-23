'use strict';
// ------------------------------------------------------------------ paneles y atajos
function toggleSide(which) {
  const cls = which === 'left' ? 'noleft' : 'noright';
  document.body.classList.toggle(cls);
  pref.set(cls, document.body.classList.contains(cls));
  renderTop(); reloadRight();
  requestAnimationFrame(() => T.forEach(fitTerm));
}
function grip(el, cssVar, sign) {
  el.addEventListener('mousedown', e => {
    e.preventDefault();
    const start = e.clientX, w0 = (sign > 0 ? $('#side') : $('#right')).offsetWidth;
    el.classList.add('drag');
    const move = ev => document.body.style.setProperty(cssVar, Math.max(180, Math.min(640, w0 + sign * (ev.clientX - start))) + 'px');
    const up = () => { el.classList.remove('drag'); removeEventListener('mousemove', move); removeEventListener('mouseup', up); pref.set(cssVar, document.body.style.getPropertyValue(cssVar)); T.forEach(fitTerm); };
    addEventListener('mousemove', move); addEventListener('mouseup', up);
  });
}

$('#tglLeft').onclick = () => toggleSide('left');
$('#tglRight').onclick = () => toggleSide('right');
$('#btnNew').onclick = () => newSessionDialog();
// Un solo «+» en la cabecera de Workspaces (antes eran tres íconos sueltos: ajustes, nuevo workspace y plegar). Ajustes sigue en ☰.
$('#btnWsMas').onclick = e => {
  const r = e.currentTarget.getBoundingClientRect(), plegados = S.workspaces.every(w => w.collapsed);
  closeMenus();
  buildMenu([
    { label: 'Nueva sesión…', key: 'Ctrl+Shift+N', run: () => newSessionDialog() },
    { label: 'Nuevo workspace…', run: () => newWorkspace() },
    '-',
    { label: plegados ? 'Expandir todos los workspaces' : 'Plegar todos los workspaces', run: () => S.workspaces.forEach(w => patchWs(w.id, { collapsed: !plegados })) },
  ], r.left, r.bottom + 4);
};
$('#btnMenu').onclick = e => { const r = e.currentTarget.getBoundingClientRect(); closeMenus(); buildMenu(mainMenu(), r.left, r.bottom + 4); };
$('#btnRecent').onclick = e => { const r = e.currentTarget.getBoundingClientRect(); closeMenus(); buildMenu(recentMenu(), r.left, r.bottom + 4); };
$('#btnBuscar').onclick = () => openBuscador();
$('#rtabs').onclick = e => { const t = e.target.closest('[data-t]')?.dataset.t; if (t) setRtab(t); };
$('#tree').addEventListener('contextmenu', e => { if (e.target.closest('.wsrow,.srow')) return; e.preventDefault(); menu(e, [{ label: 'Nuevo workspace', run: newWorkspace }, { label: 'Nueva sesión', key: 'Ctrl+Shift+N', run: () => newSessionDialog() }]); });
grip($('#gripL'), '--leftw', 1);
grip($('#gripR'), '--rightw', -1);
// Como en Alethe: Esc sale del modo foco (en captura, antes de que la terminal se quede la tecla).
addEventListener('keydown', e => {
  if (e.key === 'Escape' && S.zen && !document.querySelector('.veil,.menu,.pop')) { e.preventDefault(); e.stopPropagation(); toggleZen(S.sel); }
}, true);
addEventListener('keydown', e => {
  if (e.key === 'Escape') { closeMenus(); const v = [...document.querySelectorAll('.veil')].pop(); if (v) v._cancel ? v._cancel() : v.remove(); }
  if (e.ctrlKey && e.shiftKey && e.code === 'KeyN') { e.preventDefault(); newSessionDialog(); }
  if (e.ctrlKey && e.shiftKey && e.code === 'KeyP') { e.preventDefault(); openBuscador(); }
  if (e.ctrlKey && e.shiftKey && e.code === 'KeyF') { e.preventDefault(); if (S.sel) toggleZen(S.sel); }
  if (e.ctrlKey && e.shiftKey && e.code === 'KeyK') { e.preventDefault(); setRtab('tasks'); setTimeout(() => $('#taskInput')?.focus(), 30); }
  if (e.ctrlKey && e.shiftKey && (e.code === 'ArrowUp' || e.code === 'ArrowDown')) {
    e.preventDefault();
    const list = stageSessions(), i = list.findIndex(x => x.id === S.sel);
    if (list.length) select(list[(i + (e.code === 'ArrowDown' ? 1 : -1) + list.length) % list.length].id, S.activas);
  }
  if (e.ctrlKey && e.shiftKey && e.code === 'KeyB') { e.preventDefault(); toggleSide('left'); }
  if (e.ctrlKey && e.shiftKey && e.code === 'KeyE') { e.preventDefault(); toggleSide('right'); }
  if (e.ctrlKey && (e.code === 'PageUp' || e.code === 'PageDown')) {
    e.preventDefault();
    const list = stageSessions(), i = list.findIndex(s => s.id === S.sel);
    if (list.length) select(list[(i + (e.code === 'PageDown' ? 1 : -1) + list.length) % list.length].id, S.activas);
  }
});
addEventListener('resize', () => T.forEach(fitTerm));
// Super+W (o la X) cierra la ventana sin preguntar y es fácil equivocarse: el navegador muestra su cartel de confirmación
// si la página lo pide. Las sesiones viven en el servidor y siguen aunque se cierre, pero se pierde la vista armada.
// Solo con sesiones abiertas y sin cartel en recargas propias; el texto del cartel lo pone el navegador, no se cambia.
addEventListener('beforeunload', e => {
  if (S.recargando || !S.sessions.length) return;
  e.preventDefault(); e.returnValue = '';
});

// Un link http(s) dentro de un markdown (cuerpo de un PR, visor) se abre en el navegador predeterminado del sistema.
// Sin esto lo abriría el Chromium que hace de ventana de la app, que no tiene por qué ser el navegador del usuario.
document.addEventListener('click', e => {
  const a = e.target.closest?.('a[href]');
  if (!a || !/^https?:\/\//i.test(a.href) || new URL(a.href).origin === location.origin) return;
  e.preventDefault();
  openUrl(a.href);
});

(async function boot() {
  // El panel derecho arranca cerrado: le quita lugar a la terminal y se abre solo al elegir una pestaña. Si lo dejaste abierto,
  // se recuerda (pref «noright» en false).
  // La vista Activas va con el filtro «Activas» del árbol (render.js): si quedó guardada sin él, se sale.
  if (S.activas && filtroArbol() !== 'activas') setActivas(false);
  for (const k of ['noleft', 'noright']) if (pref.get(k, k === 'noright')) document.body.classList.add(k);
  for (const v of ['--leftw', '--rightw']) { const w = pref.get(v, null); if (w) document.body.style.setProperty(v, w); }
  await document.fonts.load("13px 'CPM Nerd Mono'").catch(() => {});
  try { S.settings = { ...S.settings, ...(await api('GET', '/api/settings')) }; await loadTermFont(S.settings.fontFamily); applySettings(); } catch (e) { fail(e); }
  try { S.profiles = await api('GET', '/api/profiles'); } catch (e) { fail(e); }
  $('#rtabs').replaceChildren(...[['tasks', 'Tareas', 'tasks'], ['git', 'Git', 'git'], ['prs', 'Pull requests abiertos', 'pr'], ['jira', 'Tarjeta de Jira', 'ticket'], ['files', 'Archivos', 'files'], ['doc', 'Visor de archivos', 'eye'], ['notes', 'Notas del workspace', 'notes'], ['info', 'Sesión', 'info']]
    .map(([k, t, i]) => h('button', { 'data-t': k, title: t, 'aria-label': t }, icon(ICONS[i]))));
  // Los botones de la barra superior son solo ícono: el nombre accesible sale del title.
  document.querySelectorAll('.top button[title]:not([aria-label])').forEach(b => b.setAttribute('aria-label', b.title));
  renderRight();
  connectEvents();
  jiraInit();
  // Precarga de la bandeja de PRs: unos segundos después de arrancar, para no competir con lo primero que se dibuja. Si la
  // lista guardada no pasó PB_FRESH no se pide de nuevo.
  setTimeout(() => { if (!pbOpen && pbStale()) pbLoad(false); }, 3000);
})();
