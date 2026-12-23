'use strict';
// ------------------------------------------------------------------ menú contextual
function closeMenus() { document.querySelectorAll('.menu').forEach(m => m.remove()); }
function closeChildren(m) {
  m.querySelectorAll(':scope > .it.open').forEach(o => o.classList.remove('open'));
  document.querySelectorAll('.menu.child').forEach(c => { if (c._parent === m) { closeChildren(c); c.remove(); } });
}
function buildMenu(items, x, y) {
  const m = h('div', { class: 'menu' });
  for (const it of items) {
    if (!it) continue;
    if (it === '-') { m.append(h('div', { class: 'sep' })); continue; }
    if (it.header) { m.append(h('div', { class: 'hd' }, it.header)); continue; }
    const row = h('div', { class: 'it' + (it.danger ? ' danger' : '') + (it.disabled ? ' off' : '') },
      it.color ? h('i', { class: 'sq', style: { background: it.color } }) : null, it.label, h('span', { class: 'k' }, it.sub ? '›' : it.key || ''));
    row.addEventListener('mouseenter', () => {
      closeChildren(m);
      if (!it.sub) return;
      row.classList.add('open');
      const r = row.getBoundingClientRect();
      const child = buildMenu(it.sub(), r.right + 2, r.top - 4);
      child.classList.add('child');
      child._parent = m;
    });
    if (!it.sub) row.addEventListener('click', () => { closeMenus(); it.run?.(); });
    m.append(row);
  }
  document.body.append(m);
  // Que no se salga de la pantalla.
  const r = m.getBoundingClientRect();
  m.style.left = Math.max(4, Math.min(x, innerWidth - r.width - 4)) + 'px';
  m.style.top = Math.max(4, Math.min(y, innerHeight - r.height - 4)) + 'px';
  return m;
}
function menu(e, items) { closeMenus(); buildMenu(items, e.clientX, e.clientY); }
addEventListener('mousedown', e => { if (!e.target.closest('.menu')) closeMenus(); }, true);
// Esta ventana es una app: el menú del navegador (Atrás, Guardar como, Inspeccionar…) no va. Se deja en los campos
// de texto para poder cortar, copiar y pegar. Donde la app tiene su propio menú, lo abre ella.
addEventListener('contextmenu', e => { if (!e.target.closest('input,textarea,select,[contenteditable="true"]')) e.preventDefault(); });
addEventListener('blur', closeMenus);

function sessionMenu(s) {
  const p = profile(s.profile);
  return [
    { header: `${sName(s)} · ${p.label || p.name}` },
    { label: 'Renombrar', key: 'doble clic', run: () => renameSession(s) },
    { label: 'Abrir en VS Code', run: () => openExt('vscode', s.cwd) },
    { label: 'Abrir carpeta', run: () => openExt('folder', s.cwd) },
    { label: s.kind === 'claude' ? 'Reiniciar (retoma la conversación)' : 'Reiniciar', run: () => restartSession(s) },
    s.kind === 'claude' ? { label: 'Bifurcar la conversación', disabled: !s.claudeSession, run: () => forkSession(s) } : null,
    S.profiles.length > 1 ? { label: 'Abrir con otra cuenta', sub: () => S.profiles.filter(o => o.name !== s.profile).map(o => ({ label: o.label || o.name, color: o.color, run: () => createSession({ workspace: s.workspace, profile: o.name, cwd: s.cwd, kind: 'claude' }) })) } : null,
    { label: 'Mover a workspace', sub: () => [...S.workspaces.filter(w => w.id !== s.workspace).map(w => ({ label: w.name, color: w.color, run: () => moveSession(s.id, w.id) })), '-', { label: 'Workspace nuevo…', run: async () => { const w = await newWorkspace(); if (w) moveSession(s.id, w.id); } }] },
    s.state === 'done' ? { label: 'Marcar como vista', run: () => api('POST', `/api/sessions/${s.id}/seen`).catch(fail) } : null,
    '-',
    { label: 'Cerrar sesión', danger: true, key: 'clic medio', run: () => closeSession(s) },
  ];
}

function wsMenu(w) {
  const i = S.workspaces.indexOf(w), n = wsSessions(w.id).length;
  const dest = S.workspaces.find(x => x.id !== w.id);
  return [
    { header: w.name },
    { label: 'Nueva sesión acá', run: () => newSessionDialog({ workspace: w.id }) },
    { label: 'Renombrar', run: async () => { const t = await ask('Renombrar workspace', w.name); if (t) patchWs(w.id, { name: t }); } },
    { label: 'Color', sub: () => COLORS.map(c => ({ label: c === w.color ? 'actual' : c, color: c, run: () => patchWs(w.id, { color: c }) })) },
    { label: 'Mover en la lista', sub: () => [{ label: 'Subir', disabled: i === 0, run: () => swapWs(i, i - 1) }, { label: 'Bajar', disabled: i === S.workspaces.length - 1, run: () => swapWs(i, i + 1) }] },
    '-',
    { label: 'Borrar workspace', danger: true, disabled: S.workspaces.length === 1, run: async () => {
      const msg = n ? `¿Borrar «${w.name}»? Sus ${n} sesiones (y sus tareas) pasan a «${dest.name}».` : `¿Borrar «${w.name}»?`;
      if (await confirmBox(msg, 'Borrar workspace', { danger: true })) api('DELETE', `/api/workspaces/${w.id}`).catch(fail);
    } },
  ];
}

function termMenu(s, t) {
  return [
    { label: 'Copiar', key: 'Ctrl+Shift+C', disabled: !t.term.hasSelection(), run: () => copy(cleanSelection(t.term.getSelection())) },
    { label: 'Pegar', key: 'Ctrl+Shift+V', run: () => pasteClipboard(s.id, t.term) },
    { label: 'Seleccionar todo', run: () => t.term.selectAll() },
    { label: 'Limpiar pantalla', run: () => t.term.clear() },
    '-',
    { label: 'Sesión', sub: () => sessionMenu(s).slice(1) },
  ];
}

function fileMenu(s, rel, isDir) {
  const abs = s.cwd.replace(/\/$/, '') + '/' + rel;
  if (isDir) return [{ header: rel },
    { label: 'Nueva sesión en esta carpeta', run: () => newSessionDialog({ workspace: s.workspace, profile: s.profile, cwd: abs }) },
    { label: 'Abrir en VS Code', run: () => openExt('vscode', abs) }, { label: 'Mostrar en la carpeta', run: () => openExt('folder', abs) }, { label: 'Copiar ruta', run: () => copy(abs) }];
  return [{ header: rel }, ...docItems(s, abs, 0),
    s.kind === 'claude' ? { label: 'Mencionar en Claude (@ruta)', run: () => typeInto(s.id, '@' + rel + ' ') } : null];
}

function mainMenu() {
  return [
    { label: 'Nueva sesión', key: 'Ctrl+Shift+N', run: () => newSessionDialog() },
    { label: 'Nuevo workspace', run: () => newWorkspace() },
    '-',
    { label: 'Ajustes y apariencia…', run: settingsDialog },
    { label: 'Atajos de teclado', run: shortcuts },
    '-',
    { label: 'Recargar la ventana', key: 'las sesiones siguen', run: recargar },
  ];
}

function recentMenu() {
  const list = S.recent.map(sessionById).filter(Boolean);
  return list.length ? [{ header: 'Recientes' }, ...list.map(s => ({ label: `${s.name} · ${wsById(s.workspace)?.name || ''}`, color: profile(s.profile).color, key: stateTxt(s), run: () => select(s.id) }))]
    : [{ label: 'Todavía no abriste ninguna sesión', disabled: true }];
}

function shortcuts() {
  const rows = [['Ctrl+Shift+N', 'Nueva sesión'], ['Ctrl+Shift+K', 'Agregar una tarea'], ['Ctrl+Shift+B / Ctrl+Shift+E', 'Mostrar u ocultar el panel izquierdo / derecho'],
    ['Ctrl+Shift+↑ / ↓', 'Sesión anterior / siguiente del workspace'], ['Ctrl+Shift+C / Ctrl+Shift+V', 'Copiar / pegar en la terminal'],
    ['Clic en una URL o ruta', 'Menú: navegador, vista previa, VS Code, carpeta…'], ['Clic medio en una pestaña', 'Cerrar la sesión'], ['Doble clic en una sesión o tarea', 'Renombrar o editar'],
    ['Ctrl+Enter en el commit', 'Hacer commit'], ['Esc', 'Cerrar menús y ventanas']];
  viewer('Atajos de teclado', h('div', { class: 'mb' }, h('div', { class: 'kv', style: { gridTemplateColumns: '240px 1fr' } }, ...rows.flatMap(([k, v]) => [h('div', {}, h('kbd', {}, k)), h('div', { style: { fontFamily: 'var(--sans)' } }, v)]))));
}
