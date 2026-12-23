'use strict';
// ------------------------------------------------------------------ render general
function render() {
  jiraRender(); // el tablero de Jira tapa la zona principal; elegir una sesión lo cierra (ver select)
  renderTop();
  renderTree();
  renderAgentTotal();
  renderActivity();
  renderStage();
  renderBoards();
  renderRight();
}

function renderTop() {
  const s = sessionById(S.sel), w = S.activas ? null : wsById(activeWs());
  $('#crumb').replaceChildren(...(S.activas ? [h('i', { class: 'dot working' }), h('b', {}, 'Activas')] : w ? [h('span', { style: { color: w.color } }, '■'), h('b', {}, w.name)] : []),
    ...(s ? [h('span', {}, '›'), h('span', {}, sName(s))] : []));
  $('#accts').replaceChildren(dictButton(), usageButton());
  $('#tglLeft').classList.toggle('on', !document.body.classList.contains('noleft'));
  $('#tglRight').classList.toggle('on', !document.body.classList.contains('noright'));
}

const chevron = () => { const s = document.createElementNS('http://www.w3.org/2000/svg', 'svg'); s.setAttribute('viewBox', '0 0 24 24'); s.classList.add('chev'); s.innerHTML = '<path d="M6 9l6 6 6-6"/>'; return s; };

// Filtro del árbol (debajo de «Workspaces»): todas las sesiones, solo las activas (trabajando, terminadas o que te esperan) o
// solo las inactivas. Reemplaza al grupo «Activas», que repetía las sesiones fuera de su workspace. Con «Activas», elegir una
// sesión entra en la vista Activas (pestañas de todos los workspaces juntas, ver stageSessions), como hacía el grupo.
const URGENCIA = { attention: 0, working: 1, done: 2 };
const FILTROS_ARBOL = [['todas', 'Todas'], ['activas', 'Activas'], ['inactivas', 'Inactivas']];
const filtroArbol = () => { const f = pref.get('filtroArbol', 'todas'); return FILTROS_ARBOL.some(([k]) => k === f) ? f : 'todas'; };
const pasaFiltro = (s, f) => f === 'todas' || (f === 'activas') === ACTIVE_STATES.includes(s.state);

function filtroArbolSeg() {
  const f = filtroArbol(), activas = S.sessions.filter(s => ACTIVE_STATES.includes(s.state)).length;
  return h('div', { class: 'nseg afiltro', role: 'group', 'aria-label': 'Qué sesiones mostrar' }, ...FILTROS_ARBOL.map(([k, l]) =>
    h('button', { type: 'button', class: f === k ? 'on' : '', 'aria-pressed': String(f === k),
      onclick: () => { pref.set('filtroArbol', k); if (k !== 'activas' && S.activas) { setActivas(false); render(); } else renderTree(); } },
      l, k === 'activas' && activas ? h('span', { class: 'ct' }, String(activas)) : null)));
}

function renderTree() {
  const f = filtroArbol();
  const grupos = S.workspaces.map(w => {
    let list = wsSessions(w.id).filter(s => pasaFiltro(s, f));
    // En «Activas» primero las que te esperan, después las que trabajan y al final las que terminaron.
    if (f === 'activas') list = [...list].sort((a, b) => URGENCIA[a.state] - URGENCIA[b.state]);
    // Filtrando, un workspace sin sesiones que pasen no se muestra: es ruido.
    if (f !== 'todas' && !list.length) return null;
    const toggle = () => patchWs(w.id, { collapsed: !w.collapsed });
    const row = h('div', { class: 'wsrow', title: w.name, role: 'button', tabindex: '0', 'aria-expanded': String(!w.collapsed), 'aria-label': `Workspace ${w.name}, ${list.length} sesiones`,
      onclick: toggle,
      onkeydown: e => { if (e.target === row && (e.key === 'Enter' || e.key === ' ')) { e.preventDefault(); toggle(); } },
      oncontextmenu: e => { e.preventDefault(); menu(e, wsMenu(w)); },
      ondragover: e => { e.preventDefault(); row.classList.add('drop'); },
      ondragleave: () => row.classList.remove('drop'),
      ondrop: e => { e.preventDefault(); row.classList.remove('drop'); const id = e.dataTransfer.getData('text/cpm-session'); if (id) moveSession(id, w.id); },
    }, chevron(), h('i', { class: 'sw', style: { background: w.color } }), h('span', { class: 'nm' }, w.name), h('span', { class: 'ct' }, String(list.length)),
      h('button', { class: 'ib add', title: 'Nueva sesión en este workspace', 'aria-label': `Nueva sesión en ${w.name}`, onclick: e => { e.stopPropagation(); newSessionDialog({ workspace: w.id }); } }, '+'));
    const enActivas = f === 'activas';
    const sess = h('div', { class: 'sess' }, porRepo(list).map(g => g.items.length === 1 ? sessionRow(g.items[0], undefined, enActivas) : repoGroup(w, g, enActivas)));
    if (!list.length) sess.append(h('div', { class: 'srow', style: { color: 'var(--dim)', cursor: 'default', height: '30px', fontSize: '12px' } }, 'vacío: arrastrá una sesión o tocá +'));
    return h('div', { class: 'ws' + (w.collapsed ? ' collapsed' : '') }, row, sess);
  }).filter(Boolean);
  const vacio = !grupos.length ? h('div', { class: 'afiltro-vacio' }, f === 'activas' ? 'Ninguna sesión activa.' : 'Ninguna sesión inactiva.') : null;
  $('#tree').replaceChildren(filtroArbolSeg(), ...grupos, vacio || '');
}

// porRepo junta las sesiones de un workspace por repo de git, como Orca: un worktree (tienda-worktrees/…) cae dentro de su
// repo (tienda) aunque viva en otra carpeta; el dueño lo dice git (s.git.root, ver internal/repoinfo). Cada grupo queda donde
// aparece su primera sesión, así el orden manual de las sesiones se respeta. Una carpeta sin git es un grupo de una.
function porRepo(list) {
  const grupos = [], porRaiz = new Map();
  for (const s of list) {
    const r = s.git?.root;
    if (r && porRaiz.has(r)) { porRaiz.get(r).items.push(s); continue; }
    const g = { root: r || '', name: s.git?.name || '', items: [s] };
    grupos.push(g);
    if (r) porRaiz.set(r, g);
  }
  return grupos;
}

// repoGroup: cabecera del repo (se pliega) y sus sesiones debajo. Plegado queda guardado por workspace y repo.
function repoGroup(w, g, enActivas = false) {
  const clave = `repoPlegado:${w.id}:${g.root}`, plegado = pref.get(clave, false);
  const toggle = () => { pref.set(clave, !plegado); renderTree(); };
  const atentas = g.items.filter(s => s.state === 'attention').length;
  const row = h('div', { class: 'reporow', role: 'button', tabindex: '0', title: home(g.root), 'aria-expanded': String(!plegado), 'aria-label': `Repo ${g.name}, ${g.items.length} sesiones`,
    onclick: toggle,
    onkeydown: e => { if (e.target === row && (e.key === 'Enter' || e.key === ' ')) { e.preventDefault(); toggle(); } },
    oncontextmenu: e => { e.preventDefault(); menu(e, repoMenu(w, g)); },
  }, chevron(), svgIcon(ICONO_REPO, 'ri'), h('span', { class: 'nm' }, g.name), atentas ? h('i', { class: 'dot attention', title: `${atentas} te ${atentas === 1 ? 'espera' : 'esperan'}` }) : null, h('span', { class: 'ct' }, String(g.items.length)));
  return h('div', { class: 'repo' + (plegado ? ' collapsed' : '') }, row, h('div', { class: 'rsess' }, g.items.map(s => sessionRow(s, undefined, enActivas, true))));
}

function repoMenu(w, g) {
  return [
    { header: g.name },
    { label: 'Nueva sesión en este repo', run: () => newSessionDialog({ workspace: w.id, cwd: g.root }) },
    { label: 'Abrir en VS Code', run: () => openExt('vscode', g.root) },
    { label: 'Abrir carpeta', run: () => openExt('folder', g.root) },
  ];
}

const ICONO_REPO = '<path d="M4 6h6l2 2h8v10H4z"/>';
const ICONO_RAMA = '<circle cx="6" cy="6" r="2.5"/><circle cx="6" cy="18" r="2.5"/><path d="M6 8.5v7"/>';
const ICONO_ESCUDO = '<path d="M12 3l8 3v6c0 5-3.5 8-8 9-4.5-1-8-4-8-9V6z"/><path d="M12 8v5"/><path d="M12 16h.01"/>';
const ICONO_WORKTREE = '<circle cx="6" cy="5" r="2.5"/><circle cx="18" cy="9" r="2.5"/><circle cx="6" cy="19" r="2.5"/><path d="M6 7.5v9M18 11.5c0 4-6 3-12 5"/>';
const svgIcon = (d, cls) => { const v = icon(d); v.classList.add(...cls.split(' ')); v.setAttribute('aria-hidden', 'true'); return v; };

function sessionRow(s, wsName, inActivas = false, enRepo = false) {
  const p = profile(s.profile), g = s.git;
  // Una sesión aparece en su workspace y en «Activas»: se marca solo la fila del lugar donde estás, no las dos.
  const sel = s.id === S.sel && inActivas === S.activas;
  const cuenta = p.label || p.name;
  // Chip de Jira solo para una tarjeta vinculada: la clave de la rama ya se lee en la segunda línea.
  const clave = s.jira?.key || '';
  // Fuera de un grupo, si la sesión no se llama como su repo, el repo va al lado del nombre: así se sabe de dónde es.
  const repoAlLado = g && !enRepo && g.name && g.name !== s.name ? h('span', { class: 'rp' }, ' · ' + g.name) : null;
  // Segunda línea: la rama (con otro ícono si es un worktree) en vez de la ruta, que queda en el tooltip.
  // Sin git va solo el nombre de la carpeta: la ruta entera no entra y se cortaba; completa queda en el tooltip.
  const donde = g ? [svgIcon(g.worktree ? ICONO_WORKTREE : ICONO_RAMA, g.worktree ? 'bi wt' : 'bi'), h('span', { class: 'bn' }, g.branch || 'sin rama')] : [h('span', { class: 'bn' }, base(s.cwd))];
  const estado = s.state === 'attention' || s.state === 'working' ? h('span', { class: 'st' }, ' · ' + stateTxt(s)) : null;
  const titulo = [home(s.cwd), s.skipPermissions ? 'Permiso total: claude no pide permiso para nada' : null, g ? `${g.name}${g.worktree ? ' (worktree)' : ''} · ${g.branch || 'sin rama'}` : 'sin git', `${cuenta} · ${stateTxt(s)}${s.detail ? ' — ' + s.detail : ''}`].filter(Boolean).join('\n');
  return h('div', { class: 'srow' + (enRepo ? ' enrepo' : '') + (sel ? ' sel' : ''), draggable: 'true', role: 'button', tabindex: '0', 'aria-current': sel ? 'true' : null, title: titulo,
    onclick: () => select(s.id, inActivas),
    onkeydown: e => { if (e.target === e.currentTarget && (e.key === 'Enter' || e.key === ' ')) { e.preventDefault(); select(s.id, inActivas); } },
    ondblclick: () => renameSession(s),
    oncontextmenu: e => { e.preventDefault(); menu(e, sessionMenu(s)); },
    ondragstart: e => { e.dataTransfer.setData('text/cpm-session', s.id); e.currentTarget.classList.add('dragging'); },
    ondragend: e => e.currentTarget.classList.remove('dragging'),
  }, h('i', { class: 'dot ' + s.state }),
    h('div', { class: 'tx' }, h('div', { class: 't1' }, (s.kind === 'shell' ? '$ ' : s.orchestrator ? '◆ ' : '') + sName(s), repoAlLado),
      h('div', { class: 't2' }, wsName ? h('i', { class: 'wsq', style: { background: wsById(s.workspace)?.color } }) : null, wsName ? h('span', {}, wsName + ' · ') : null, ...donde, estado)),
    agentChip(s),
    // Permiso total: un escudo naranja, para que no se confunda con una sesión que pide permisos.
    s.skipPermissions ? h('span', { class: 'skipb', role: 'img', 'aria-label': 'Permiso total' }, svgIcon(ICONO_ESCUDO, 'bi')) : null,
    clave ? h('span', { class: 'jchip', title: 'Tarjeta de Jira: ' + clave }, clave) : null,
    // La cuenta va como un punto de su color (antes un círculo con la inicial, que competía con el estado de la sesión).
    h('span', { class: 'acc', title: 'Cuenta ' + cuenta, role: 'img', 'aria-label': 'Cuenta ' + cuenta, style: { background: p.color } }));
}
