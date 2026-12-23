'use strict';
function renderTabsOnly() {
  const wid = activeWs();
  $('#tabs').replaceChildren(...stageSessions().map(s => {
    const p = profile(s.profile);
    return h('div', { class: 'tab' + (s.id === S.sel ? ' sel' : ''), role: 'tab', tabindex: '0', 'aria-selected': String(s.id === S.sel), onkeydown: e => { if (e.target === e.currentTarget && (e.key === 'Enter' || e.key === ' ')) { e.preventDefault(); select(s.id); } }, style: { '--acc': p.color, '--sc': sessionColor(s) }, title: s.cwd,
      onclick: () => select(s.id, S.activas), oncontextmenu: e => { e.preventDefault(); menu(e, sessionMenu(s)); },
      onauxclick: e => { if (e.button === 1) closeSession(s); },
    }, S.activas ? h('i', { class: 'wsq', title: wsById(s.workspace)?.name, style: { background: wsById(s.workspace)?.color } }) : null, h('i', { class: 'dot ' + s.state }), h('span', { class: 'nm' }, sName(s)),
      h('button', { class: 'x', title: 'Cerrar sesión', 'aria-label': 'Cerrar sesión ' + s.name, onclick: e => { e.stopPropagation(); closeSession(s); } }, '×'));
  }), h('button', { class: 'ib', title: 'Nueva sesión en este workspace', style: { margin: '3px 4px' }, onclick: () => newSessionDialog({ workspace: wid }) }, '+'));
}

// Conversaciones previas de la carpeta de la sesión (las guarda la cuenta). Retomar abre una sesión
// nueva con --resume: la actual no se toca.
async function recentChats(s) {
  let list = [];
  try { list = await api('GET', `/api/sessions/${s.id}/chats`); } catch (e) { return fail(e); }
  const veil = h('div', { class: 'veil' },
    h('div', { class: 'modal' }, h('div', { class: 'mh' }, h('span', { class: 'grow' }, 'Chats recientes · ' + home(s.cwd)), h('button', { class: 'ib', onclick: () => veil.remove(), title: 'Cerrar (Esc)' }, '✕')),
      h('div', { class: 'mb' }, list.length ? list.map(c => h('div', { class: 'mrow', onclick: () => { veil.remove(); createSession({ workspace: s.workspace, profile: s.profile, cwd: s.cwd, kind: 'claude', name: s.name, resume: c.id }); } },
        h('div', { class: 'mx' }, h('div', { class: 'm1' }, h('b', {}, c.title || '(sin texto)')), h('div', { class: 'm2' }, ago(c.at) + ' · ' + c.id.slice(0, 8) + (c.id === s.claudeSession ? ' · la de esta sesión' : '')))))
        : h('div', { class: 'muted' }, 'Esta carpeta todavía no tiene conversaciones con esta cuenta.'))));
  veil._cancel = () => veil.remove();
  closeOnBackdrop(veil, () => veil.remove());
  document.body.append(veil);
}

// Conversaciones de todas las cuentas y carpetas, para retomar una desde «Nueva sesión» sin tener antes otra sesión abierta.
// Devuelve la elegida ({id, title, path, profile, ...}) o null. Cada conversación solo se retoma con la cuenta que la creó:
// el archivo vive en la carpeta de esa cuenta, por eso cada fila lleva la suya y el filtro solo recorta la lista. Con onlyCwd
// solo lista las de esa carpeta.
function pickChat(pre = '', onlyCwd = '') {
  return new Promise(resolve => {
    let acct = pre, rows = [], more = true, loading = false;
    const list = h('div', {}), moreBtn = h('button', { class: 'btn', style: { margin: '8px auto', display: 'none' } }, 'Ver más');
    const sel = h('select', {}, h('option', { value: '' }, 'Todas las cuentas'), ...S.profiles.map(p => h('option', { value: p.name, selected: p.name === acct }, p.label || p.name)));
    const done = v => { veil.remove(); resolve(v); };
    const paint = () => {
      list.replaceChildren(...(rows.length ? rows.map(c => h('div', { class: 'mrow', onclick: () => done(c) },
        h('i', { class: 'adot', style: { background: profile(c.profile).color, marginTop: '4px' } }),
        h('div', { class: 'mx' }, h('div', { class: 'm1' }, h('b', {}, c.title || '(sin texto)')),
          h('div', { class: 'm2' }, [c.name, ago(c.at), profile(c.profile).label || c.profile].join(' · '), h('span', { class: 'muted', title: c.path }, ' · ' + home(c.path)))))) :
        [h('div', { class: 'muted' }, loading ? 'Buscando…' : 'No hay conversaciones' + (acct ? ' de esa cuenta.' : '.'))]));
      moreBtn.style.display = more && rows.length ? '' : 'none';
    };
    const load = async reset => {
      if (reset) { rows = []; more = true; }
      loading = true; paint();
      const mine = acct;
      let page = [];
      try { page = await api('GET', `/api/m/chats?profile=${encodeURIComponent(acct)}&offset=${rows.length}` + (onlyCwd ? '&cwd=' + encodeURIComponent(onlyCwd) : '')); } catch (e) { fail(e); }
      if (mine !== acct) return; // se cambió de cuenta mientras cargaba
      loading = false;
      rows = rows.concat(page); more = page.length > 0; paint();
    };
    sel.addEventListener('change', () => { acct = sel.value; load(true); });
    moreBtn.addEventListener('click', () => load(false));
    const veil = h('div', { class: 'veil' },
      h('div', { class: 'modal' }, h('div', { class: 'mh' }, h('span', { class: 'grow' }, onlyCwd ? 'Retomar un chat de ' + base(onlyCwd) : 'Retomar un chat'), h('button', { class: 'ib', onclick: () => done(null), title: 'Cerrar (Esc)' }, '✕')),
        h('div', { class: 'mb' }, h('div', { class: 'field' }, h('label', {}, 'Cuenta'), sel), list, moreBtn)));
    veil._cancel = () => done(null);
    closeOnBackdrop(veil, () => done(null));
    document.body.append(veil);
    load(true);
  });
}

// Barra de iconos de cada sesión (lo que antes eran más de veinte opciones del clic derecho).
function paneTools(s) {
  const z = ib(S.zen ? 'Salir del modo foco (Esc)' : 'Modo foco: la terminal flota sobre todo (Ctrl+Shift+F). Esc o clic afuera para salir', S.zen ? 'unfocus' : 'focus', () => toggleZen(s.id));
  if (S.zen) z.classList.add('on');
  return h('span', { class: 'ptools' }, z,
    s.mode === 'chat' ? shellToggle(s) : null,
    s.kind === 'claude' ? ib('Chats recientes de esta carpeta: retomar una conversación', 'clock', () => recentChats(s)) : null,
    (() => { const b = ib('Abrir la carpeta en VS Code', 'vscode', () => openExt('vscode', s.cwd)); b.classList.add('vsc'); return b; })(),
    ib('Mostrar la carpeta en el sistema', 'folder', () => reveal(s)),
    ib('Cambios de git de esta carpeta', 'git', () => { select(s.id); setRtab('git'); }),
    s.kind === 'claude' ? ib(s.claudeSession ? 'Bifurcar la conversación (copia; la original no se toca)' : 'Bifurcar: la sesión todavía no tiene conversación', 'copy', () => s.claudeSession && forkSession(s)) : null,
    ib(s.kind === 'claude' ? 'Reiniciar (retoma la conversación)' : 'Reiniciar', 'refresh', () => restartSession(s)),
    ib('Cerrar la sesión', 'trash', () => closeSession(s)));
}

// Modo foco: oculta paneles y deja solo la terminal elegida, aunque la vista sea grilla.
function toggleZen(id) {
  S.zen = !S.zen;
  document.body.classList.toggle('zen', S.zen);
  document.querySelector('.zenback')?.remove();
  if (S.zen) document.body.append(h('div', { class: 'zenback', onclick: () => toggleZen(S.sel) }));
  if (id && id !== S.sel) select(id); else render();
  markFocus();
}

function markFocus() {
  document.querySelectorAll('.pane').forEach(p => {
    p.classList.toggle('focus', p.dataset.id === S.sel && document.querySelectorAll('.pane').length > 1);
    p.classList.toggle('zenpane', S.zen && p.dataset.id === S.sel);
  });
  // Acá no se reajustan las terminales: esto corre con cada aviso del servidor. Si el panel cambia de tamaño al flotar (o al
  // volver), lo ve el ResizeObserver de la terminal.
}

// Lo que se ve: en pestañas, la sesión elegida; en grilla, todas las del workspace.
// Solo se rearma el DOM cuando cambia ese conjunto; un cambio de estado (hook) no toca las terminales.
let stageKey = '';
function renderStage() {
  renderTabsOnly();
  chatRefresh();
  for (const id of [...T.keys()]) if (!sessionById(id)) dropTerm(id);

  const stage = $('#stage'), parking = $('#parking');
  const wid = activeWs();
  const list = stageSessions();
  const visible = S.view === 'grid' ? list : list.filter(s => s.id === S.sel);
  const key = S.view + (S.activas ? 'a' : '') + (S.zen ? 'z' : '') + '|' + visible.map(s => s.id + ':' + s.name + ':' + (s.claudeSession ? 1 : 0) + ':' + (s.mode || '') + (CHAT_SHELL.has(s.id) ? 't' : '')).join(',');
  if (key === stageKey) {
    for (const s of visible) {
      const d = stage.querySelector(`.pane[data-id="${s.id}"] .phd .dot`);
      if (d) d.className = 'dot ' + s.state;
      const st = stage.querySelector(`.pane[data-id="${s.id}"] .phd .st`);
      if (st) st.textContent = statusTxt(s);
    }
    markFocus();
    return;
  }
  stageKey = key;
  // Las que aparecen recién ahora las trajo alguien que está usando esta ventana: reclaman el tamaño (ver termClaim). Las que ya
  // se veían no, porque este rearmado también lo dispara un cambio de nombre hecho desde otra ventana.
  for (const s of visible) { const t = T.get(s.id); if (t && termHidden(t)) t.foreign = false; }

  for (const t of T.values()) if (!visible.some(s => s.id === t.id) && t.el.parentElement !== parking) { setWebgl(t, false); parking.append(t.el); }
  stage.querySelectorAll(':scope > .grid, :scope > .empty').forEach(e => e.remove());

  if (!visible.length) {
    stage.append(h('div', { class: 'empty' }, h('h2', {}, S.activas ? 'No hay sesiones activas' : S.sessions.length ? 'Este workspace está vacío' : 'Sin sesiones todavía'),
      h('p', {}, 'Cada sesión trabaja en su carpeta, con la cuenta que elijas. Agrupalas en workspaces desde el panel izquierdo; el clic derecho tiene casi todo.'),
      h('button', { class: 'primary', onclick: () => newSessionDialog({ workspace: wid }) }, '+ Nueva sesión'),
      h('div', { class: 'muted' }, h('kbd', {}, 'Ctrl'), ' ', h('kbd', {}, 'Shift'), ' ', h('kbd', {}, 'N'))));
    return;
  }
  const n = visible.length;
  const cols = n === 1 ? 1 : n <= 4 ? 2 : 3;
  const grid = h('div', { class: 'grid' + (n === 1 ? ' single' : ''), style: { gridTemplateColumns: `repeat(${cols}, minmax(0,1fr))`, gridAutoRows: 'minmax(0,1fr)', padding: n === 1 ? '0' : '6px' } });
  for (const s of visible) {
    const t = ensureTerm(s);
    const p = profile(s.profile);
    const pane = h('div', { class: 'pane', 'data-id': s.id, style: { '--acc': p.color, '--sc': sessionColor(s) } },
      h('div', { class: 'phd', oncontextmenu: e => { e.preventDefault(); menu(e, sessionMenu(s)); }, onclick: () => select(s.id, S.activas) },
        h('span', { class: 'av', 'aria-hidden': 'true' }, (s.name || '?').trim().charAt(0).toUpperCase()),
        h('i', { class: 'dot ' + s.state }), h('b', {}, sName(s)),
        // En modo chat la carpeta y la rama ya están en el pie del chat: no se repiten acá.
        ...(s.mode === 'chat' ? [] : [h('span', { class: 'cw' }, home(s.cwd)), copyPathButton(s), branchChip(s)]), h('div', { class: 'grow' }),
        h('span', { class: 'st' }, statusTxt(s)), s.kind === 'claude' ? modeSeg(s) : null, paneTools(s),
        h('span', { class: 'prof', style: { color: p.color, font: '700 10.5px var(--mono)' } }, p.label || p.name)));
    // En modo chat la terminal (que queda en el shell de la carpeta) se estaciona y se muestra la conversación.
    // Si se pidió, la terminal va debajo del chat, con una barra para cambiarle el alto.
    if (s.kind === 'claude' && s.mode === 'chat') {
      pane.append(chatPane(s));
      if (CHAT_SHELL.has(s.id)) { pane.classList.add('chatsh'); pane.append(shellGrip(pane), t.el); }
      else if (t.el.parentElement !== parking) { setWebgl(t, false); parking.append(t.el); }
    } else pane.append(t.el);
    if (s.orchestrator) pane.append(boardGrip(s), boardOf(s).el);
    grid.append(pane);
  }
  stage.append(grid);
  markFocus();
  // Al volver a una pestaña el terminal estuvo estacionado (sin tamaño) y el viewport quedó arriba: se baja al final
  // después del ajuste, que reacomoda las filas.
  requestAnimationFrame(() => {
    const terms = visible.filter(s => s.mode !== 'chat' || CHAT_SHELL.has(s.id));
    for (const s of terms) { const t = T.get(s.id); termFlush(t); setWebgl(t, true); t.cols = 0; fitTerm(t); snapBottom(t); }
    requestAnimationFrame(() => { for (const s of terms) snapBottom(T.get(s.id)); });
    setTimeout(() => { for (const s of terms) snapBottom(T.get(s.id)); }, 200);
  });
}
