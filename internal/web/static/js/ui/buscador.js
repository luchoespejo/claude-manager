'use strict';
// ------------------------------------------------------------------ buscador «Saltar a…» (como el de Orca)
// Se abre con la caja «Buscar» de arriba del panel izquierdo o con Ctrl+Shift+P (Ctrl+K no: en la terminal borra hasta el final
// de la línea). Lista lo que se puede abrir de un salto: las sesiones, ordenadas por su último movimiento; las carpetas donde
// trabajan (el repo principal o un worktree, con su rama); y los workspaces. Se maneja con el teclado: escribir filtra, ↑↓
// mueven, Enter abre, Tab cambia el filtro, Ctrl+1…9 abre la sesión de ese número y Esc cierra. No busca archivos ni contenido.

ICONS.search = '<circle cx="11" cy="11" r="7"/><path d="M20 20l-3.5-3.5"/>';
ICONS.claude = '<path d="M12 3v18M3 12h18M5.6 5.6l12.8 12.8M18.4 5.6L5.6 18.4"/>'; // asterisco, como el de claude
ICONS.orch = '<circle cx="12" cy="5" r="2"/><circle cx="5" cy="19" r="2"/><circle cx="19" cy="19" r="2"/><path d="M12 7v4M12 11l-6 6M12 11l6 6"/>';

const BUSCAR_FILTROS = [['todo', 'Todo'], ['sesiones', 'Sesiones'], ['carpetas', 'Carpetas'], ['workspaces', 'Workspaces']];
const BUSCAR_MAX = 6; // por sección sin filtro escrito; «Ver más» muestra el resto

// hace: tiempo relativo corto (1 min, 3 h, 2 d) desde milisegundos Unix.
function hace(ms) {
  if (!ms) return '';
  const m = Math.max(0, Math.round((Date.now() - ms) / 60000));
  return m < 1 ? 'ahora' : m < 60 ? `${m} min` : m < 1440 ? `${Math.round(m / 60)} h` : `${Math.round(m / 1440)} d`;
}

// Las carpetas salen de las sesiones: una por cwd, con el repo y la rama que informa git, y el último movimiento de sus sesiones.
function buscarCarpetas() {
  const por = new Map();
  for (const s of S.sessions) {
    const c = por.get(s.cwd) || { cwd: s.cwd, git: s.git, at: 0, sesiones: [] };
    c.sesiones.push(s);
    c.at = Math.max(c.at, s.activeAt || 0);
    if (!c.git && s.git) c.git = s.git;
    por.set(s.cwd, c);
  }
  return [...por.values()].sort((a, b) => b.at - a.at);
}

function buscarItems() {
  const reciente = id => { const i = S.recent.indexOf(id); return i < 0 ? 99 : i; };
  // Las sesiones van por su último movimiento; las que nunca se movieron, por el orden en que se abrieron por última vez.
  const sesiones = [...S.sessions].sort((a, b) => (b.activeAt || 0) - (a.activeAt || 0) || reciente(a.id) - reciente(b.id)).map(s => ({
    tipo: 'sesiones', id: 's:' + s.id, titulo: sName(s), at: s.activeAt, estado: s.state,
    icono: s.kind === 'shell' ? 'term' : s.orchestrator ? 'orch' : 'claude',
    chips: [wsById(s.workspace)?.name, s.git?.name && s.git?.branch ? `${s.git.name} · ${s.git.branch}` : s.git?.name || base(s.cwd)].filter(Boolean),
    texto: [sName(s), s.cwd, s.git?.name, s.git?.branch, wsById(s.workspace)?.name, s.profile].join(' '),
    abrir: () => select(s.id),
  }));
  const carpetas = buscarCarpetas().map(c => {
    const top = [...c.sesiones].sort((a, b) => (b.activeAt || 0) - (a.activeAt || 0))[0];
    return {
      tipo: 'carpetas', id: 'c:' + c.cwd, titulo: c.git?.branch || base(c.cwd), at: c.at,
      marca: c.git ? (c.git.worktree ? 'worktree' : 'principal') : '', sub: home(c.cwd), chips: [c.git?.name].filter(Boolean),
      texto: [c.cwd, c.git?.name, c.git?.branch].join(' '),
      abrir: () => select(top.id),
    };
  });
  const workspaces = S.workspaces.map(w => {
    const ss = wsSessions(w.id), top = [...ss].sort((a, b) => (b.activeAt || 0) - (a.activeAt || 0))[0];
    return {
      tipo: 'workspaces', id: 'w:' + w.id, titulo: w.name, at: Math.max(0, ...ss.map(s => s.activeAt || 0)),
      sub: `${ss.length} ${ss.length === 1 ? 'sesión' : 'sesiones'}`, color: w.color, texto: w.name,
      abrir: () => { if (top) select(top.id); else { pref.set('ws', w.id); render(); } },
    };
  });
  return { sesiones, carpetas, workspaces };
}

// Coincide si todas las palabras escritas aparecen en el texto del ítem (en cualquier orden).
const buscarCoincide = (it, q) => q.split(/\s+/).filter(Boolean).every(p => it.texto.toLowerCase().includes(p));

function openBuscador() {
  if (document.querySelector('.veil .bsc')) return;
  let filtro = 'todo', sel = 0, vista = [], todos = new Set();
  const input = h('input', { class: 'bsc-q', placeholder: 'Saltar a…', spellcheck: 'false', 'aria-label': 'Buscar sesiones, carpetas y workspaces', 'aria-controls': 'bsc-lista' });
  const filtroBtn = h('button', { class: 'bsc-filtro', title: 'Cambiar el filtro (Tab)', onclick: () => { cambiarFiltro(); input.focus(); } });
  const lista = h('div', { class: 'bsc-lista', id: 'bsc-lista', role: 'listbox' });
  const close = () => { veil.remove(); };
  const veil = h('div', { class: 'veil bsc-veil' },
    h('div', { class: 'modal bsc', role: 'dialog', 'aria-label': 'Saltar a' },
      h('div', { class: 'bsc-top' }, icon(ICONS.search), input, filtroBtn),
      lista,
      h('div', { class: 'bsc-pie' }, ...[['Enter', 'Abrir'], ['Esc', 'Cerrar'], ['↑↓', 'Mover'], ['Tab', 'Filtrar'], ['Ctrl+1…9', 'Sesión']].flatMap(([k, t]) => [h('kbd', {}, k), h('span', {}, t)]))));
  veil._cancel = close;
  closeOnBackdrop(veil, close);

  const cambiarFiltro = () => { filtro = BUSCAR_FILTROS[(BUSCAR_FILTROS.findIndex(f => f[0] === filtro) + 1) % BUSCAR_FILTROS.length][0]; sel = 0; pintar(); };
  const abrir = it => { close(); it.abrir(); };

  function pintar() {
    filtroBtn.textContent = BUSCAR_FILTROS.find(f => f[0] === filtro)[1];
    const q = input.value.trim().toLowerCase(), items = buscarItems();
    const secciones = [['sesiones', 'Sesiones recientes'], ['carpetas', 'Carpetas y worktrees'], ['workspaces', 'Workspaces']]
      .filter(([k]) => filtro === 'todo' || filtro === k)
      .map(([k, t]) => {
        const xs = items[k].filter(it => !q || buscarCoincide(it, q));
        const corto = !q && filtro === 'todo' && !todos.has(k) && xs.length > BUSCAR_MAX;
        return { k, t, xs: corto ? xs.slice(0, BUSCAR_MAX) : xs, resto: corto ? xs.length - BUSCAR_MAX : 0 };
      })
      .filter(s => s.xs.length);
    vista = secciones.flatMap(s => s.xs);
    sel = Math.min(sel, Math.max(0, vista.length - 1));
    let n = 0, ns = 0;
    lista.replaceChildren(...(vista.length ? secciones.flatMap(s => [
      h('div', { class: 'bsc-sec' }, s.t),
      ...s.xs.map(it => {
        const i = n++, num = it.tipo === 'sesiones' && ns < 9 ? ++ns : 0;
        return h('div', { class: 'bsc-item' + (i === sel ? ' on' : ''), role: 'option', id: 'bsc-' + i, 'aria-selected': String(i === sel),
          onmousemove: () => { if (sel !== i) { sel = i; marcar(); } }, onclick: () => abrir(it) },
          it.tipo === 'workspaces' ? h('i', { class: 'bsc-ws', style: { background: it.color || 'var(--mute)' } })
            : it.tipo === 'carpetas' ? h('i', { class: 'bsc-dot' + (it.marca === 'worktree' ? ' wt' : '') })
            : icon(ICONS[it.icono] || ICONS.term),
          h('span', { class: 'bsc-tit' }, it.titulo),
          it.at ? h('span', { class: 'bsc-at' }, hace(it.at)) : null,
          it.marca ? h('span', { class: 'bsc-marca' }, it.marca) : null,
          it.sub ? h('span', { class: 'bsc-sub' }, it.sub) : null,
          h('span', { class: 'grow' }),
          ...(it.chips || []).map(c => h('span', { class: 'bsc-chip' }, c)),
          num ? h('kbd', { class: 'bsc-num' }, `Ctrl+${num}`) : null);
      }),
      s.resto ? h('button', { class: 'bsc-mas', onclick: () => { todos.add(s.k); pintar(); input.focus(); } }, `${s.resto} más · Ver más`) : null,
    ]) : [h('div', { class: 'bsc-vacio' }, h('b', {}, `Nada coincide con «${input.value.trim()}».`),
      h('span', {}, 'Probá con el nombre de la sesión, del repo o de la rama, o cambiá el filtro con Tab.'))]));
    input.setAttribute('aria-activedescendant', vista.length ? 'bsc-' + sel : '');
  }
  function marcar() {
    lista.querySelectorAll('.bsc-item').forEach((el, i) => { el.classList.toggle('on', i === sel); el.setAttribute('aria-selected', String(i === sel)); });
    lista.querySelector('.bsc-item.on')?.scrollIntoView({ block: 'nearest' });
    input.setAttribute('aria-activedescendant', 'bsc-' + sel);
  }

  input.addEventListener('input', () => { sel = 0; pintar(); });
  input.addEventListener('keydown', e => {
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); if (vista.length) { sel = (sel + (e.key === 'ArrowDown' ? 1 : -1) + vista.length) % vista.length; marcar(); } }
    else if (e.key === 'Enter') { e.preventDefault(); if (vista[sel]) abrir(vista[sel]); }
    else if (e.key === 'Tab') { e.preventDefault(); cambiarFiltro(); }
    else if (e.ctrlKey && /^Digit[1-9]$/.test(e.code)) {
      e.preventDefault();
      const s = vista.filter(it => it.tipo === 'sesiones')[Number(e.code.slice(5)) - 1];
      if (s) abrir(s);
    }
  });
  document.body.append(veil);
  pintar();
  input.focus();
}
