'use strict';
// ------------------------------------------------------------------ bandeja de pull requests
// Pestaña «Pull requests»: los PRs de todos los repos que ves en GitHub (tus organizaciones y tu usuario), no los de la
// carpeta de una sesión como el panel de la derecha. Ocupa la zona principal igual que el tablero de Jira y tiene su
// entrada fija en la barra lateral. Comentar, aprobar, mergear y los agentes revisores están en prs-acciones.js.
// No consulta sola: pide la lista al abrirse, con «Actualizar» y cuando cambia lo oculto (el servidor cachea 60 s), así no
// gasta la cuota de GitHub en segundo plano. Usa h, api, pref, menu, viewer, diffPre, openUrl, copy, toast, fail, ago,
// jiraRender y S del resto de los scripts: solo se resuelven al llamar. Todo lo de acá empieza con «pb» para no chocar con
// los nombres de paneles/prs.js, que comparten el ámbito global.

const pbCss = document.createElement('style');
pbCss.textContent = `
.pbview{display:none;position:absolute;inset:0;z-index:4;flex-direction:column;background:var(--bg)}
body.prson .pbview{display:flex}
.pbtop{flex:none;display:flex;align-items:center;gap:12px;flex-wrap:wrap;padding:12px 18px;border-bottom:1px solid var(--line)}
.pbtop b{font:700 16px var(--sans)}
.pbtop .st{font:12px var(--sans);color:var(--mute)}
.pbtop .st.ok{color:var(--ok)}.pbtop .st.bad{color:var(--bad)}
.pbtop .btn{white-space:nowrap;flex:none}
.pbown{flex:none;display:flex;align-items:center;gap:8px;flex-wrap:wrap;padding:8px 18px;border-bottom:1px solid var(--line)}
.pbown .lbl,.pbsub .lbl{font:600 11px var(--sans);letter-spacing:.12em;text-transform:uppercase;color:var(--mute)}
.pbchip{display:inline-flex;align-items:center;gap:6px;height:28px;padding:0 12px;border-radius:999px;border:1px solid var(--line);background:none;color:var(--mute);font:500 12.5px var(--sans);cursor:pointer}
.pbchip.on{border-color:var(--accent);background:var(--sel);color:var(--fg)}
.pbchip small{font:11px var(--mono);color:var(--mute)}
.pbsub{flex:none;display:flex;align-items:center;gap:14px;flex-wrap:wrap;min-height:38px;padding:4px 18px;background:var(--panel2);border-bottom:1px solid var(--line);font:13px var(--sans)}
.pbsub .cnt{margin-left:auto;font:12px var(--sans);color:var(--mute)}
.pbsub .warn{color:var(--warn);font-size:12px}
.pblv{flex:1;min-height:0;overflow:auto;scrollbar-width:thin}
.pbg{position:sticky;top:0;z-index:1;display:flex;align-items:center;gap:8px;width:100%;height:36px;padding:0 18px;border:0;border-bottom:1px solid var(--line);background:var(--panel2);color:var(--fg);font:600 13px var(--sans);cursor:pointer;text-align:left}
.pbg small{font:11px var(--mono);color:var(--mute);font-weight:400}
.pbg[aria-expanded=false] .ch{transform:rotate(-90deg)}
.pbg .ch{display:inline-block;transition:transform .15s}
.pbr{display:grid;align-items:center;column-gap:12px;min-height:50px;padding:6px 18px;border-bottom:1px solid var(--line);cursor:pointer;font:13px var(--sans)}
.pbr:hover{background:var(--hover)}
.pbr.cargando{cursor:progress;opacity:.6}
.pbr:focus-visible{outline:1px solid var(--accent);outline-offset:-1px}
.pbh{display:grid;align-items:center;column-gap:12px;height:32px;padding:0 18px;border-bottom:1px solid var(--line);font:600 11px var(--sans);letter-spacing:.08em;text-transform:uppercase;color:var(--mute)}
.pbr .ti{min-width:0}
.pbr .tt{display:flex;gap:6px;align-items:baseline;min-width:0}
.pbr .tt i{font:500 12px var(--mono);color:var(--dim);font-style:normal;flex:none}
.pbr .tt span{min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;font-weight:500}
.pbr .br{margin-top:3px;font:11.5px var(--mono);color:var(--dim);overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.pbr .mu{color:var(--mute);min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.pbppl{display:flex;flex-wrap:wrap;gap:4px;min-width:0}
.pbav{display:inline-flex;align-items:center;justify-content:center;width:22px;height:22px;border-radius:50%;font:700 9.5px var(--sans);color:var(--on-accent);flex:none;box-shadow:0 0 0 2px var(--bg)}
.pbav.team{border-radius:6px}
.pbav.pending{outline:2px solid var(--warn);outline-offset:1px}
.pbav.approved{outline:2px solid var(--ok);outline-offset:1px}
.pbav.changes{outline:2px solid var(--bad);outline-offset:1px}
.pblbl{display:inline-flex;padding:1px 7px;border-radius:9px;border:1px solid var(--line);font:500 10.5px var(--sans);color:var(--mute);white-space:nowrap}
.pbempty{padding:40px 18px;color:var(--mute);text-align:center;font:13px var(--sans)}
.pbbox .jrow .ct{color:var(--warn)}
.pbscroll{flex:1;min-height:0;overflow:auto}
.pbscroll pre.code{overflow:visible}
.pbdh{display:flex;flex-wrap:wrap;gap:18px;padding:12px 14px;border-bottom:1px solid var(--line);font:13px var(--sans)}
.pbdh>div{display:flex;flex-direction:column;gap:6px;min-width:140px}
.pbdh .lbl{font:600 10.5px var(--sans);letter-spacing:.1em;text-transform:uppercase;color:var(--mute)}
.pbdh .who{display:flex;align-items:center;gap:6px}
`;
document.head.append(pbCss);

const PB_TABS = [['review', 'Me piden revisar', p => p.toReview], ['assigned', 'Asignados a mí', p => p.assigned],
  ['mine', 'Míos', p => p.mine], ['all', 'Todos abiertos', () => true]];
// Columnas: la del PR es fija; las demás se eligen en «Columnas» y se guardan en este navegador.
const PB_COLS = [
  { id: 'author', title: 'Autor', w: '120px', on: true, cell: p => h('span', { class: 'mu', title: p.author }, pbWho(p.author)) },
  { id: 'reviewers', title: 'Revisores', w: '150px', on: true, cell: p => pbPeople(p.reviewers, 'Sin revisores') },
  { id: 'assignees', title: 'Asignados', w: '110px', on: true, cell: p => pbPeople(p.assignees, '—') },
  { id: 'checks', title: 'Checks', w: '110px', on: true, cell: p => pbChecks(p) },
  { id: 'review', title: 'Revisión', w: '140px', on: true, cell: p => pbReview(p) },
  { id: 'updated', title: 'Actualizado', w: '96px', on: true, cell: p => h('span', { class: 'mu' }, ago(Date.parse(p.updated) / 1000)) },
  { id: 'labels', title: 'Etiquetas', w: '150px', on: false, cell: p => p.labels.length ? h('div', { class: 'pbppl' }, p.labels.map(l => h('span', { class: 'pblbl', style: { borderColor: '#' + l.color } }, l.name))) : h('span', { class: 'mu' }, '—') },
  { id: 'base', title: 'Destino', w: '110px', on: false, cell: p => h('span', { class: 'mu', title: p.base }, p.base) },
  { id: 'size', title: 'Tamaño', w: '96px', on: false, cell: p => h('span', { class: 'mu' }, `+${p.additions} −${p.deletions}`) },
];
const PB_GROUPS = [['repo', 'Repo'], ['owner', 'Dueño'], ['review', 'Estado de revisión'], ['none', 'Sin agrupar']];

let pbOpen = false;
// La última bandeja buscada queda guardada en este navegador: al abrir se ve al instante y se actualiza atrás. Consultar
// GitHub tarda unos 4 s (cuatro búsquedas), y esperar eso cada vez con la pantalla vacía era la demora.
const pbSt = { data: pref.get('pbinbox', null), loading: false, seq: 0, tab: pref.get('pbtab', 'review'), q: '', fold: new Set() };
// Detalles ya traídos, por PR y fecha de actualización: si el PR no cambió, reabrirlo no vuelve a GitHub.
const pbDetails = new Map();

const pbHidden = () => { const s = S.settings?.prs || {}; return { owners: s.owners || [], repos: s.repos || [], only: s.only || [], allow: s.allow || [] }; };
const pbColsOn = () => { const saved = pref.get('pbcols', null); return PB_COLS.filter(c => saved ? saved.includes(c.id) : c.on); };
const pbWho = login => login && pbSt.data?.viewer && login.toLowerCase() === pbSt.data.viewer.toLowerCase() ? 'vos' : login || '—';
// Un color fijo por persona, para reconocerla de un vistazo entre filas.
const PB_COLORS = ['#7aa2f7', '#b8a4f7', '#4fd18b', '#ffb454', '#f7a4c0', '#7dd3c8', '#e0c27a', '#9aa3b8'];
const pbColor = s => PB_COLORS[[...s].reduce((a, c) => (a * 31 + c.charCodeAt(0)) >>> 0, 7) % PB_COLORS.length];
const PB_STATE = { pending: 'pendiente', approved: 'aprobó', changes: 'pidió cambios', commented: 'comentó', dismissed: 'descartada' };
function pbPeople(list, empty) {
  if (!list.length) return h('span', { class: 'mu' }, empty);
  return h('div', { class: 'pbppl' }, list.map(x => {
    const tail = x.login.split('/').pop();
    const ini = (x.name || tail).split(/[\s._-]+/).filter(Boolean).slice(0, 2).map(w => w[0]).join('').toUpperCase() || '?';
    const tip = `${x.team ? 'equipo ' : '@'}${x.login}${x.name ? ` · ${x.name}` : ''}${x.state ? ` · ${PB_STATE[x.state] || x.state}` : ''}`;
    return h('span', { class: `pbav${x.team ? ' team' : ''}${x.state ? ' ' + x.state : ''}`, style: { background: pbColor(x.login) }, title: tip, 'aria-label': tip }, ini);
  }));
}
function pbChecks(p) {
  const c = { success: ['✓ ok', 'ok'], failure: ['✕ fallan', 'bad'], pending: ['◷ en curso', 'warn'] }[p.checks];
  return c ? h('span', { class: 'pr-chip ' + c[1] }, c[0]) : h('span', { class: 'mu' }, 'sin checks');
}
function pbReview(p) {
  const r = { approved: ['Aprobado', 'ok'], changes: ['Cambios pedidos', 'bad'], required: ['Falta revisión', 'warn'] }[p.review];
  return h('div', { class: 'pbppl' },
    p.draft ? h('span', { class: 'pr-chip' }, 'Borrador') : null,
    r ? h('span', { class: 'pr-chip ' + r[1] }, r[0]) : null,
    p.mergeable === 'conflicts' ? h('span', { class: 'pr-chip bad', title: 'No se puede mergear sin resolver conflictos' }, 'Conflictos') : null,
    !p.draft && !r && p.mergeable !== 'conflicts' ? h('span', { class: 'mu' }, '—') : null);
}
const pbKey = p => `${p.repo}#${p.number}`;
// La lista se usa tal cual durante PB_FRESH: abrir la bandeja no consulta GitHub. «Actualizar» consulta siempre.
const PB_FRESH = 15 * 60 * 1000;
const pbStale = () => !pbSt.data || Date.now() - (pbSt.data.at || 0) > PB_FRESH;

// ---------------------------------------------------------------- abrir y cerrar
function pbShow() {
  pbOpen = true;
  if (typeof jiraSel !== 'undefined' && jiraSel) { jiraSel = null; jiraRender(); }
  document.activeElement?.blur?.(); // lo que se escriba no tiene que caer en la terminal que quedó atrás
  document.body.classList.add('prson');
  pbDraw();
  if (pbStale()) pbLoad(false);
  pbBox();
}
function pbHide() {
  if (!pbOpen) return;
  pbOpen = false;
  document.body.classList.remove('prson');
  pbBox();
}

async function pbLoad(refresh) {
  const seq = ++pbSt.seq;
  pbSt.loading = true;
  pbDraw();
  let d;
  try { d = await api('GET', '/api/prs' + (refresh ? '?refresh=1' : '')); } catch (e) { d = { error: String(e.message || e), prs: [], owners: [] }; }
  if (seq !== pbSt.seq) return; // ganó una consulta más nueva
  pbSt.loading = false;
  // Si falla, lo anterior se sigue viendo con el aviso arriba: mejor que una lista vacía.
  pbSt.data = d.error && !d.prs?.length && pbSt.data ? { ...pbSt.data, error: d.error } : d;
  if (!d.error) pref.set('pbinbox', d);
  pbDraw();
  pbBox();
}

async function pbSaveHidden(next) {
  try {
    const r = await api('PUT', '/api/settings', { prs: next });
    S.settings = { ...S.settings, prs: r.prs };
    pbLoad(false);
  } catch (e) { fail(e); }
}
const pbHas = (list, v) => list.some(x => x.toLowerCase() === v.toLowerCase());
function pbToggleOwner(o) {
  const hd = pbHidden();
  pbSaveHidden({ ...hd, owners: pbHas(hd.owners, o) ? hd.owners.filter(x => x.toLowerCase() !== o.toLowerCase()) : [...hd.owners, o] });
}
// Ocultar un repo: en un dueño «solo los tildados» es destildarlo; en los demás, sumarlo a los ocultos.
const pbHideRepo = repo => {
  const hd = pbHidden(), owner = repo.split('/')[0];
  pbSaveHidden(pbHas(hd.only, owner) ? { ...hd, allow: hd.allow.filter(x => x.toLowerCase() !== repo.toLowerCase()) } : { ...hd, repos: [...hd.repos, repo] });
};
const pbShowRepo = repo => pbSaveHidden({ ...pbHidden(), repos: pbHidden().repos.filter(x => x.toLowerCase() !== repo.toLowerCase()) });

// ---------------------------------------------------------------- barra lateral
function pbBox() {
  const box = document.getElementById('prbox');
  if (!box) return;
  const n = (pbSt.data?.prs || []).filter(p => p.toReview).length;
  box.replaceChildren(h('div', { class: 'jh' }, 'GitHub'),
    h('div', { class: 'jrow' + (pbOpen ? ' on' : ''), style: { '--c': 'var(--accent)' }, role: 'button', tabindex: '0', title: 'Pull requests de tus repos',
      onclick: () => pbShow(), onkeydown: e => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); pbShow(); } } },
    h('i'), h('span', { class: 'nm' }, 'Pull requests'),
    n ? h('span', { class: 'ct', title: `${n} te piden revisión` }, `● ${n}`) : null));
}

// ---------------------------------------------------------------- vista
function pbFiltered() {
  const d = pbSt.data, q = pbSt.q.trim().toLowerCase().replace(/^#/, '');
  const tab = PB_TABS.find(t => t[0] === pbSt.tab) || PB_TABS[0];
  return (d?.prs || []).filter(tab[2]).filter(p => !q || String(p.number) === q
    || [p.title, p.repo, p.head, p.author].some(x => (x || '').toLowerCase().includes(q)));
}
function pbGroupOf(p, by) {
  if (by === 'owner') return p.owner;
  if (by === 'review') return p.draft ? 'Borradores' : { approved: 'Aprobados', changes: 'Con cambios pedidos', required: 'Falta revisión' }[p.review] || 'Sin decisión';
  if (by === 'none') return '';
  return p.repo;
}

function pbDraw() {
  const view = document.getElementById('prview');
  if (!view || !pbOpen) return;
  const d = pbSt.data || {};
  const f = document.activeElement, typing = f?.classList?.contains('pbq') && view.contains(f) ? [f.selectionStart, f.selectionEnd] : null;
  const status = d.error ? h('span', { class: 'st bad', title: d.error }, '⚠ ' + d.error)
    : pbSt.loading && !d.at ? h('span', { class: 'st' }, 'Consultando GitHub…')
    : d.viewer ? h('span', { class: 'st ok' }, '● conectado con gh') : null;
  const top = h('div', { class: 'pbtop' }, h('b', {}, 'Pull requests'),
    d.viewer ? h('span', { class: 'st' }, `GitHub · @${d.viewer}`) : null, status,
    d.at ? h('span', { class: 'st' }, `actualizado ${ago(d.at / 1000)}`) : null,
    h('div', { style: { flexGrow: 1 } }),
    h('button', { class: 'btn', onclick: () => pbLoad(true) }, pbSt.loading ? 'Actualizando…' : 'Actualizar'),
    h('button', { class: 'btn', 'aria-haspopup': 'menu', onclick: e => pbColsMenu(e) }, 'Columnas'),
    h('button', { class: 'btn', onclick: () => pbHide() }, 'Volver a las sesiones'));

  const hd = pbHidden();
  const owners = d.owners || [];
  const per = o => (d.prs || []).filter(p => p.owner.toLowerCase() === o.toLowerCase()).length;
  const own = h('div', { class: 'pbown' }, h('span', { class: 'lbl' }, 'Dueños'),
    owners.map(o => {
      const on = !pbHas(hd.owners, o);
      return h('button', { class: 'pbchip' + (on ? ' on' : ''), 'aria-pressed': String(on), title: on ? `Ocultar los PRs de ${o}` : `Mostrar los PRs de ${o}`, onclick: () => pbToggleOwner(o) },
        on ? '✓ ' : '', o, o === d.viewer ? h('small', {}, 'personal') : null, on ? h('small', {}, String(per(o))) : null);
    }),
    h('button', { class: 'pbchip', title: 'Elegir qué repos se ven de cada dueño', onclick: () => pbReposDialog() }, 'Elegir repos…'),
    hd.repos.length ? h('button', { class: 'pbchip', 'aria-haspopup': 'menu', onclick: e => menu(e, [{ header: 'Repos ocultos: tocá para mostrar' }, ...hd.repos.map(r => ({ label: r, run: () => pbShowRepo(r) }))]) },
      `${hd.repos.length} ${hd.repos.length === 1 ? 'repo oculto' : 'repos ocultos'}`) : null);

  const search = h('input', { type: 'search', class: 'jq pbq', placeholder: 'Buscar título, #número, rama o repo', value: pbSt.q, spellcheck: 'false', 'aria-label': 'Buscar pull requests' });
  search.addEventListener('input', () => { pbSt.q = search.value; pbDraw(); });
  const count = t => (d.prs || []).filter(t[2]).length;
  const tabs = h('div', { class: 'jtabs', role: 'tablist', 'aria-label': 'Filtro' }, PB_TABS.map(t =>
    h('button', { role: 'tab', class: pbSt.tab === t[0] ? 'on' : '', 'aria-selected': String(pbSt.tab === t[0]),
      onclick: () => { pbSt.tab = t[0]; pref.set('pbtab', t[0]); pbDraw(); } },
    t[1], h('small', { style: t[0] === 'review' && count(t) ? { color: 'var(--warn)' } : null }, String(count(t))))), search);

  const by = pref.get('pbgroup', 'repo');
  const list = pbFiltered();
  const sel = h('select', { 'aria-label': 'Agrupar por', onchange: e => { pref.set('pbgroup', e.target.value); pbDraw(); } },
    PB_GROUPS.map(([v, t]) => h('option', { value: v, selected: v === by }, t)));
  const sub = h('div', { class: 'pbsub' }, h('span', { class: 'lbl' }, 'Agrupar por'), sel,
    d.truncated && pbSt.tab === 'all' ? h('span', { class: 'warn', title: 'GitHub devuelve hasta 50 por búsqueda' }, 'Algún dueño tiene más de 50 abiertos: se ven los 50 más recientes de cada uno') : null,
    h('span', { class: 'cnt', 'aria-live': 'polite' }, pbSt.loading ? 'Cargando…' : `${list.length} ${list.length === 1 ? 'mostrado' : 'mostrados'}`));

  view.replaceChildren(top, own, tabs, sub, pbBody(list, by));
  if (typing) { const s2 = view.querySelector('input.pbq'); s2.focus(); s2.setSelectionRange(...typing); }
}

function pbBody(list, by) {
  const d = pbSt.data;
  if (!d) return h('div', { class: 'pbempty' }, 'Consultando GitHub…');
  if (!list.length) {
    const why = pbSt.q.trim() ? 'Ningún pull request coincide con la búsqueda.'
      : pbSt.tab === 'review' ? 'Nadie te pidió revisión en los repos que se ven.'
      : pbSt.tab === 'all' && d.owners?.length && d.owners.every(o => pbHas(pbHidden().owners, o)) ? 'Ocultaste todos los dueños: prendé alguno arriba.'
      : 'No hay pull requests abiertos acá.';
    return h('div', { class: 'pblv' }, h('div', { class: 'pbempty' }, why));
  }
  const cols = pbColsOn();
  const grid = `minmax(260px,1fr) ${cols.map(c => c.w).join(' ')}`;
  const head = h('div', { class: 'pbh', style: { gridTemplateColumns: grid } }, h('span', {}, 'Pull request'), cols.map(c => h('span', {}, c.title)));
  const groups = new Map();
  for (const p of list) { const g = pbGroupOf(p, by); if (!groups.has(g)) groups.set(g, []); groups.get(g).push(p); }
  const out = [head];
  for (const [g, items] of groups) {
    const open = !pbSt.fold.has(g);
    if (g) out.push(h('button', { class: 'pbg', 'aria-expanded': String(open), onclick: () => { open ? pbSt.fold.add(g) : pbSt.fold.delete(g); pbDraw(); },
      oncontextmenu: by === 'repo' ? e => { e.preventDefault(); menu(e, [{ header: g }, { label: 'Ocultar este repo', run: () => pbHideRepo(g) }]); } : null },
    h('span', { class: 'ch', 'aria-hidden': 'true' }, '▾'), g, h('small', {}, String(items.length))));
    if (open) out.push(...items.map(p => pbRow(p, grid, cols, by)));
  }
  return h('div', { class: 'pblv' }, out);
}

function pbRow(p, grid, cols, by) {
  return h('div', { class: 'pbr', style: { gridTemplateColumns: grid }, role: 'button', tabindex: '0', title: p.title,
    onclick: () => pbDetail(p),
    onkeydown: e => { if (e.target === e.currentTarget && (e.key === 'Enter' || e.key === ' ')) { e.preventDefault(); pbDetail(p); } },
    oncontextmenu: e => { e.preventDefault(); menu(e, pbMenu(p)); } },
  h('div', { class: 'ti' },
    h('div', { class: 'tt' }, h('i', {}, '#' + p.number), h('span', {}, p.title)),
    h('div', { class: 'br' }, `${by === 'repo' ? '' : p.repo + ' · '}${p.head} → ${p.base}`)),
  cols.map(c => h('div', { style: { minWidth: 0 } }, c.cell(p))));
}

const pbMenu = p => [{ header: `#${p.number} · ${p.repo}` },
  { label: 'Abrir detalle', key: 'Enter', run: () => pbDetail(p) },
  { label: 'Abrir en GitHub', run: () => openUrl(p.url) },
  '-',
  { label: 'Revisar con…', sub: () => pbReviewItems(p) },
  ...pbActionItems(p),
  '-',
  { label: 'Copiar link', run: () => copy(p.url) },
  { label: 'Copiar rama', run: () => copy(p.head) },
  '-',
  { label: `Ocultar ${p.repo}`, run: () => pbHideRepo(p.repo) },
  { label: `Ocultar todo ${p.owner}`, run: () => pbToggleOwner(p.owner) }];

function pbColsMenu(e) {
  const on = pbColsOn().map(c => c.id);
  menu(e, [{ header: 'Columnas visibles' }, ...PB_COLS.map(c => ({ label: (on.includes(c.id) ? '✓ ' : '  ') + c.title, run: () => {
    pref.set('pbcols', on.includes(c.id) ? on.filter(x => x !== c.id) : [...on, c.id]);
    pbDraw();
  } }))]);
}

// Detalle: lo mismo que el panel de la derecha (descripción y diff) más revisores, asignados y etiquetas, por repo y número.
async function pbDetail(p) {
  // La ventana abre al instante con lo que ya trae la lista (autor, rama, revisores, estado y acciones); la descripción y
  // el diff llegan después en el mismo lugar.
  const meta = h('div', { class: 'pbdh' },
    h('div', {}, h('span', { class: 'lbl' }, 'Autor'), h('span', {}, pbWho(p.author))),
    h('div', {}, h('span', { class: 'lbl' }, 'Rama'), h('span', { class: 'mono' }, `${p.head} → ${p.base}`)),
    h('div', {}, h('span', { class: 'lbl' }, 'Revisores'), p.reviewers.length ? p.reviewers.map(x => h('span', { class: 'who' }, pbPeople([x], ''), `${x.team ? '' : '@'}${x.login}`, h('span', { class: 'mu' }, ` · ${PB_STATE[x.state] || ''}`))) : h('span', { class: 'mu' }, 'Sin revisores')),
    h('div', {}, h('span', { class: 'lbl' }, 'Asignados'), p.assignees.length ? p.assignees.map(x => h('span', { class: 'who' }, pbPeople([x], ''), '@' + x.login)) : h('span', { class: 'mu' }, '—')),
    h('div', {}, h('span', { class: 'lbl' }, 'Estado'), pbChecks(p), pbReview(p)),
    p.labels.length ? h('div', {}, h('span', { class: 'lbl' }, 'Etiquetas'), h('div', { class: 'pbppl' }, p.labels.map(l => h('span', { class: 'pblbl', style: { borderColor: '#' + l.color } }, l.name)))) : null);
  // Las acciones arriba del detalle: lo normal es leer el diff y decidir ahí mismo.
  const act = h('div', { class: 'pbact' },
    h('button', { class: 'primary', 'aria-haspopup': 'menu', onclick: e => { const r = e.currentTarget.getBoundingClientRect(); closeMenus(); buildMenu(pbReviewItems(p), r.left, r.bottom + 4); } }, 'Revisar con…'),
    h('div', { class: 'grow' }),
    h('button', { class: 'btn', onclick: () => pbReviewDialog(p, 'comment') }, 'Comentar'),
    h('button', { class: 'btn', onclick: () => pbReviewDialog(p, 'request_changes') }, 'Pedir cambios'),
    h('button', { class: 'btn', onclick: () => pbReviewDialog(p, 'approve') }, 'Aprobar'),
    h('button', { class: 'btn', onclick: () => pbMergeDialog(p) }, 'Mergear'));
  const slot = h('div', { class: 'pr-body muted' }, 'Trayendo la descripción y el diff…');
  viewer(`${p.repo} #${p.number} · ${p.title}`, h('div', { class: 'pbscroll' }, act, meta, slot),
    [['Abrir en GitHub', 'link', () => openUrl(p.url)], ['Copiar link', 'copy', () => copy(p.url)]]);
  const key = `${pbKey(p)}@${p.updated}`;
  let d = pbDetails.get(key);
  if (!d) {
    const [owner, repo] = p.repo.split('/');
    try { d = await api('GET', `/api/prs/${encodeURIComponent(owner)}/${encodeURIComponent(repo)}/${p.number}`); } catch (e) {
      slot.replaceChildren(String(e.message || e)); return;
    }
    if (pbDetails.size > 30) pbDetails.delete(pbDetails.keys().next().value);
    pbDetails.set(key, d);
  }
  if (!slot.isConnected) return; // se cerró la ventana mientras llegaba
  const body = d.pr.body && d.pr.body.trim()
    ? h('div', { class: 'md pr-body', html: DOMPurify.sanitize(marked.parse(d.pr.body)) })
    : h('div', { class: 'pr-body muted' }, 'Sin descripción.');
  const diff = d.diffError ? h('div', { class: 'mb muted' }, 'No se pudo traer el diff: ' + d.diffError)
    : d.diff.trim() ? diffPre(d.diff) : h('div', { class: 'mb muted' }, 'Sin diferencias de texto.');
  slot.replaceWith(body, diff);
}

pbBox();
