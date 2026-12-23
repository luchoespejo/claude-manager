// Vista «Lista» de Jira: la misma que la pestaña de tareas de Orca. Pestañas de filtro (Asignado, Reportado, Todo abierto,
// Hecho y Con sesión), búsqueda por texto o clave, «Sprint actual» y una tabla agrupada por estado, con cada grupo plegable.
// Cada filtro es una consulta a Jira (/search): lo que ya trae el tablero es solo «lo mío», no alcanza para Reportado o
// Todo abierto. Usa h, api, pref, menu, toast, svgIcon, openUrl, jiraAgo, jiraCardMenu, jiraDetailDialog, jiraOpenDialog
// y select del resto de los scripts: solo se resuelven al llamar.

const jiraListCss = document.createElement('style');
jiraListCss.textContent = `
.jtabs{flex:none;display:flex;align-items:center;gap:20px;padding:0 18px;border-bottom:1px solid var(--line);overflow-x:auto;scrollbar-width:none}
.jtabs [role=tab]{border:0;background:none;padding:10px 2px;border-bottom:2px solid transparent;color:var(--mute);font:500 13px var(--sans);cursor:pointer;display:flex;gap:6px;align-items:center;white-space:nowrap;flex:none}
.jtabs [role=tab]:hover{color:var(--fg)}
.jtabs [role=tab].on{color:var(--fg);border-bottom-color:var(--accent)}
.jtabs [role=tab] small{font:500 11.5px var(--mono);color:var(--mute)}
.jtabs .jq{width:220px;min-width:140px;height:30px;margin-left:auto;flex:0 1 220px}
.jsubh{flex:none;display:flex;align-items:center;gap:16px;min-height:40px;padding:4px 18px;background:var(--panel2);border-bottom:1px solid var(--line);flex-wrap:wrap}
.jsubh .lbl{font:600 11px var(--sans);letter-spacing:.12em;text-transform:uppercase;color:var(--mute)}
.jsubh .mid{display:flex;align-items:center;gap:12px;margin:0 auto}
.jsubh .cnt{font:12px var(--sans);color:var(--mute)}
.jchk{display:flex;align-items:center;gap:6px;font:13px var(--sans);color:var(--fg);cursor:pointer}
.jchk.off{color:var(--dim);cursor:default}
.jlv{flex:1;min-height:0;overflow:auto;container-type:inline-size;scrollbar-width:thin}
.jlh,.jlr{display:grid;grid-template-columns:88px minmax(180px,1fr) 132px 96px 150px 96px 96px;align-items:center;column-gap:12px;padding:0 18px}
.jlh{position:sticky;top:0;z-index:2;height:34px;background:var(--bg);border-bottom:1px solid var(--line);font:600 11px var(--sans);letter-spacing:.08em;text-transform:uppercase;color:var(--mute)}
.jlg{position:sticky;top:34px;z-index:1;display:flex;align-items:center;gap:8px;width:100%;height:36px;padding:0 18px;border:0;border-bottom:1px solid var(--line);background:var(--panel2);color:var(--fg);font:500 13px var(--sans);cursor:pointer;text-align:left}
.jlg:hover{background:var(--hover)}
.jlg small{font:12px var(--sans);color:var(--mute)}
.jlg svg{width:12px;height:12px;fill:none;stroke:var(--mute);stroke-width:2.5;stroke-linecap:round;transition:transform .15s}
.jlg[aria-expanded=false] svg{transform:rotate(-90deg)}
.jlr{min-height:48px;padding-top:6px;padding-bottom:6px;border-bottom:1px solid var(--line);cursor:pointer}
.jlr:hover{background:var(--hover)}
.jlr:focus-visible{outline:1px solid var(--accent);outline-offset:-1px}
.jlr .k{font:12px var(--mono);color:var(--mute);white-space:nowrap}
.jlr .ti{min-width:0}
.jlr .tt{display:flex;gap:8px;align-items:center;min-width:0}
.jlr .tt h3{margin:0;min-width:0;font:500 13px var(--sans);color:var(--fg);white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.jlr .tt .km{display:none;flex:none;font:11px var(--mono);color:var(--mute)}
.jlr .cx{display:flex;gap:4px;align-items:center;margin-top:3px;min-width:0}
.jlr .cx span{max-width:160px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;font:10.5px var(--sans);color:var(--mute)}
.jlr .cx .lb{padding:1px 6px;border:1px solid var(--line);border-radius:9px}
.jlr .cx .ss{color:var(--ok);font-weight:600}
.jlr .mini{display:none;gap:6px;align-items:center;margin-top:4px;min-width:0}
.jst{display:inline-block;max-width:100%;padding:2px 8px;border-radius:10px;border:1px solid var(--line);background:#8b93a71a;color:var(--mute);font:500 11.5px var(--sans);white-space:nowrap;overflow:hidden;text-overflow:ellipsis;vertical-align:middle}
.jst.doing{border-color:#7aa2f74d;background:#7aa2f71a;color:#a9c1fb}
.jst.done{border-color:#4fd18b4d;background:#4fd18b1a;color:#8fe3b5}
.jpri{font:500 12.5px var(--sans);color:var(--mute);white-space:nowrap}
.jpri.high{color:var(--bad)}.jpri.medium{color:var(--warn)}.jpri.low{color:var(--accent)}
.jas{display:flex;align-items:center;gap:8px;min-width:0;font:12.5px var(--sans);color:var(--fg)}
.jas span:last-child{min-width:0;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.jas .av{flex:none;width:20px;height:20px;border-radius:50%;background:var(--sel);color:var(--fg);display:flex;align-items:center;justify-content:center;font:700 10px var(--sans)}
.jas.none{color:var(--mute)}
.jup{font:12px var(--sans);color:var(--mute);white-space:nowrap}
.jac{display:flex;gap:2px;justify-content:flex-end}
.jac .ib{width:28px;padding:0}
.jac .ib.go{color:var(--ok)}
.jlmsg{padding:40px 18px;text-align:center;color:var(--mute);font:13px/1.5 var(--sans)}
.jlmsg b{display:block;color:var(--fg);font-weight:600;margin-bottom:4px}
.jlerr{padding:10px 18px;border-bottom:1px solid var(--line);color:var(--bad);font:12.5px var(--sans);display:flex;gap:12px;align-items:center}
.jsk{padding:12px 18px;border-bottom:1px solid var(--line)}
.jsk i{display:block;height:12px;border-radius:4px;background:var(--panel2);animation:jsk 1.2s ease-in-out infinite}
.jsk i+i{margin-top:8px;width:60%}
@keyframes jsk{50%{opacity:.45}}
.jbd{flex:1;min-height:0;display:flex;align-items:flex-start;gap:12px;padding:12px 18px;overflow:auto;scrollbar-width:thin}
.jbc{flex:none;width:288px;max-height:100%;display:flex;flex-direction:column;border:1px solid var(--line);border-radius:8px;background:#1c20304d;transition:border-color .15s,opacity .15s}
.jbc.drop{border-color:var(--accent);box-shadow:0 0 0 1px var(--accent)}
.jbc.moving{opacity:.5}
.jbh{flex:none;display:flex;align-items:center;justify-content:space-between;gap:8px;height:38px;padding:0 12px;border-bottom:1px solid var(--line);cursor:grab}
.jbh:focus-visible{outline:1px solid var(--accent);outline-offset:-1px}
.jbh .jst{font-weight:600}
.jbh small{font:12px var(--sans);color:var(--mute)}
.jbl{min-height:64px;overflow-y:auto;padding:8px;display:flex;flex-direction:column;gap:8px;scrollbar-width:thin}
.jbe{display:flex;align-items:center;justify-content:center;height:48px;border:1px dashed var(--line);border-radius:6px;font:12px var(--sans);color:var(--mute)}
.jbk{flex:none;border:1px solid var(--line);border-radius:6px;background:var(--bg);padding:8px 12px;cursor:grab;transition:background .12s}
.jbk:hover{background:var(--hover)}
.jbk:focus-visible{outline:1px solid var(--accent)}
.jbk.dragging{opacity:.5}
.jbk .hd{display:flex;align-items:flex-start;justify-content:space-between;gap:8px}
.jbk .kk{display:flex;gap:6px;align-items:center;font:11.5px var(--mono);color:var(--mute);min-width:0}
.jbk .kk .jpri{font:500 11px var(--sans)}
.jbk h3{margin:4px 0 0;font:500 13px/1.35 var(--sans);color:var(--fg);display:-webkit-box;-webkit-line-clamp:2;-webkit-box-orient:vertical;overflow:hidden}
.jbk .jac{opacity:0;transition:opacity .12s}
.jbk:hover .jac,.jbk:focus-within .jac{opacity:1}
.jbk .jac .ib{width:24px;height:24px;min-width:24px}
.jbk .jac .ib svg{width:14px;height:14px}
.jbk .lbs{display:flex;gap:4px;margin-top:6px;min-width:0}
.jbk .lbs span{max-width:140px;padding:1px 6px;border:1px solid var(--line);border-radius:9px;font:10.5px var(--sans);color:var(--mute);white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.jbk .ft{display:flex;align-items:center;justify-content:space-between;gap:8px;margin-top:6px;font:11.5px var(--sans);color:var(--mute)}
.jbk .ft .jas{font-size:11.5px;color:var(--mute)}
.jbk .ft .jas .av{width:16px;height:16px;font-size:8.5px}
.jbk .ft .rt{flex:none;display:flex;gap:8px}
.jbk .ss{color:var(--ok);font-weight:600}
@media (hover:none){.jbk .jac{opacity:1}}
@media (prefers-reduced-motion:reduce){.jsk i{animation:none}.jlg svg,.jbc,.jbk,.jbk .jac{transition:none}}
@container (max-width:900px){.jlh,.jlr{grid-template-columns:88px minmax(180px,1fr) 132px 96px 96px 96px}.jlh .c-as,.jlr .c-as{display:none}}
@container (max-width:760px){
  .jlh{display:none}
  .jlg{top:0}
  .jlr{grid-template-columns:minmax(0,1fr) auto}
  .jlr>.k,.jlr>.c-st,.jlr>.c-pr,.jlr>.c-as,.jlr>.c-up,.jlr .cx{display:none}
  .jlr .tt .km{display:inline}
  .jlr .mini{display:flex}
}
`;
document.head.append(jiraListCss);

const JPRESETS = [['assigned', 'Asignado'], ['reported', 'Reportado'], ['all', 'Todo abierto'], ['done', 'Hecho'], ['keys', 'Con sesión']];
const jiraList = {}; // cuenta -> { preset, q, sprint, issues, error, fetchedAt, loading, seq, fold:Set }

function jiraListState(a) {
  if (!jiraList[a.id]) {
    const p = pref.get(`jpreset:${a.id}`, 'assigned');
    jiraList[a.id] = { preset: JPRESETS.some(([k]) => k === p) ? p : 'assigned', q: '', sprint: !!pref.get(`jsprint:${a.id}`, false),
      issues: null, error: '', loading: false, seq: 0, fold: new Set() };
    jiraFromCache(a, jiraList[a.id]);
  }
  return jiraList[a.id];
}

// La última lista de cada filtro queda guardada en el navegador y se usa tal cual durante JIRA_FRESH: entrar o cambiar de
// pestaña no consulta Jira. Pasado ese tiempo se ve lo guardado y la consulta corre por detrás; «Actualizar» consulta
// siempre. Una búsqueda con texto no se guarda, porque cada una es distinta, ni «Con sesión», que depende de las sesiones
// abiertas. st.at es cuándo llegó lo que se ve (ms).
const JIRA_FRESH = 15 * 60 * 1000;
const jiraStale = st => !st.at || Date.now() - st.at > JIRA_FRESH;
const jiraCacheKey = (a, st) => st.q.trim() || st.preset === 'keys' ? '' : `jlist:${a.id}:${st.preset}:${st.sprint ? 1 : 0}`;
function jiraFromCache(a, st) {
  const k = jiraCacheKey(a, st), c = k ? pref.get(k, null) : null;
  st.issues = c?.issues || null;
  st.fetchedAt = c?.fetchedAt;
  st.at = c?.at || 0;
}

// Las tarjetas de esta cuenta que tienen alguna sesión vinculada: es el «Con espacio de trabajo» de Orca.
const jiraLinkedKeys = a => [...new Set((S.sessions || []).filter(s => s.jira && s.jira.account === a.id).map(s => s.jira.key))];
const jiraLinkedSessions = (a, key) => (S.sessions || []).filter(s => s.jira && s.jira.account === a.id && s.jira.key === key);

// seq descarta la respuesta de una consulta vieja: si se cambia de pestaña mientras carga, gana la última.
async function jiraListLoad(a, redraw) {
  const st = jiraListState(a), seq = ++st.seq, key = jiraCacheKey(a, st);
  st.loading = true;
  redraw();
  const p = new URLSearchParams({ preset: st.preset });
  if (st.q.trim()) p.set('q', st.q.trim());
  if (st.sprint && st.preset !== 'keys') p.set('sprint', '1');
  if (st.preset === 'keys') p.set('keys', jiraLinkedKeys(a).join(','));
  let r;
  try { r = await api('GET', `/api/jira/accounts/${a.id}/search?${p}`); } catch (e) { r = { error: String(e.message || e) }; }
  if (seq !== st.seq) return;
  if (r.issues) {
    st.issues = r.issues; st.fetchedAt = r.fetchedAt;
    if (!r.error) st.at = Date.now();
    if (key && !r.error) pref.set(key, { issues: r.issues.slice(0, 300), fetchedAt: r.fetchedAt, at: st.at });
  } else st.issues = st.issues || [];
  st.error = r.error || '';
  st.loading = false;
  redraw();
}

const jiraPrioTone = p => {
  const v = (p || '').toLowerCase();
  if (/^(highest|blocker|critical|high|major|más alta|mas alta|muy alta|alta|crítica|critica|bloqueante)$/.test(v)) return 'high';
  if (/^(medium|normal|media)$/.test(v)) return 'medium';
  if (/^(low|minor|lowest|trivial|baja|más baja|mas baja|muy baja)$/.test(v)) return 'low';
  return '';
};
const jiraStatusChip = i => h('span', { class: 'jst ' + (i.category === 'todo' ? '' : i.category), title: i.status }, i.status);
const jiraPrioText = i => h('span', { class: 'jpri ' + jiraPrioTone(i.priority) }, i.priority || '–');
const jiraAssignee = i => i.assignee
  ? h('span', { class: 'jas', title: i.assignee }, h('span', { class: 'av', 'aria-hidden': 'true' }, i.assignee.trim()[0].toUpperCase()), h('span', {}, i.assignee))
  : h('span', { class: 'jas none' }, 'Sin asignar');

const ICONO_FLECHA = '<path d="M5 12h14M13 6l6 6-6 6"/>';
const ICONO_EXTERNO = '<path d="M14 4h6v6M20 4l-9 9M18 14v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h5"/>';
const ICONO_COPIAR = '<rect x="8" y="8" width="12" height="12" rx="2"/><path d="M4 16V6a2 2 0 0 1 2-2h10"/>';
const ICONO_SESION = '<path d="M4 17l6-5-6-5M12 19h8"/>';
const ICONO_CHEV = '<path d="m6 9 6 6 6-6"/>';

const jiraCopy = (txt, what) => navigator.clipboard?.writeText(txt).then(() => toast(`${what} copiado`, 'var(--ok)'), fail);

// Un botón de la fila: no deja que el clic llegue a la fila, que abre el detalle.
const jiraRowBtn = (path, label, run, cls) => h('button', { type: 'button', class: 'ib' + (cls ? ' ' + cls : ''), title: label, 'aria-label': label,
  onclick: e => { e.stopPropagation(); run(e); } }, svgIcon(path, 'ic'));

// Acciones de un issue (fila de la lista o tarjeta del tablero): copiar, ir o abrir sesión, abrir en Jira.
function jiraActions(a, i) {
  const linked = jiraLinkedSessions(a, i.key);
  // Con sesión, la flecha lleva a esa sesión en vez de abrir otra (como el «abrir espacio de trabajo» de Orca).
  const go = linked.length
    ? jiraRowBtn(ICONO_SESION, linked.length === 1 ? `Ir a la sesión ${linked[0].name}` : `Elegir entre ${linked.length} sesiones`, e => {
      if (linked.length === 1) { jiraSel = null; jiraRender(); select(linked[0].id); return; }
      menu(e, [{ header: i.key }, ...linked.map(s => ({ label: s.name, run: () => { jiraSel = null; jiraRender(); select(s.id); } })),
        { label: 'Abrir otra sesión con este issue…', run: () => jiraOpenDialog(a, i.key) }]);
    }, 'go')
    : jiraRowBtn(ICONO_FLECHA, `Abrir sesión con ${i.key}`, () => jiraOpenDialog(a, i.key));
  return h('div', { class: 'jac' },
    jiraRowBtn(ICONO_COPIAR, `Copiar ${i.key}`, e => menu(e, [{ header: i.key },
      { label: 'Copiar clave', run: () => jiraCopy(i.key, 'Clave') },
      { label: 'Copiar título', run: () => jiraCopy(i.summary, 'Título') },
      { label: 'Copiar link', run: () => jiraCopy(i.url, 'Link') },
      { label: 'Copiar clave y título', run: () => jiraCopy(`${i.key} ${i.summary}`, 'Texto') }])),
    go,
    jiraRowBtn(ICONO_EXTERNO, `Abrir ${i.key} en Jira`, () => openUrl(i.url)));
}

function jiraListRow(a, i) {
  const linked = jiraLinkedSessions(a, i.key);
  const labels = (i.labels || []).slice(0, 3);
  const row = h('div', { class: 'jlr', role: 'button', tabindex: '0', title: i.summary,
    onclick: () => jiraDetailDialog(a, i.key),
    onkeydown: e => { if (e.target === e.currentTarget && (e.key === 'Enter' || e.key === ' ')) { e.preventDefault(); jiraDetailDialog(a, i.key); } },
    oncontextmenu: e => { e.preventDefault(); jiraCardMenu(e, a, i); } },
    h('span', { class: 'k' }, i.key),
    h('div', { class: 'ti' },
      h('div', { class: 'tt' }, h('span', { class: 'km' }, i.key), h('h3', {}, i.summary)),
      h('div', { class: 'mini' }, jiraStatusChip(i), jiraPrioText(i), h('span', { class: 'jup' }, i.assignee || 'Sin asignar')),
      h('div', { class: 'cx' }, h('span', {}, i.project), ...labels.map(l => h('span', { class: 'lb' }, l)),
        (i.labels || []).length > labels.length ? h('span', {}, `+${i.labels.length - labels.length}`) : null,
        linked.length ? h('span', { class: 'ss' }, linked.length === 1 ? '● sesión' : `● ${linked.length} sesiones`) : null)),
    h('div', { class: 'c-st' }, jiraStatusChip(i)),
    h('div', { class: 'c-pr' }, jiraPrioText(i)),
    h('div', { class: 'c-as' }, jiraAssignee(i)),
    h('span', { class: 'jup c-up', title: i.updated ? new Date(i.updated).toLocaleString('es-AR') : '' }, i.updated ? jiraAgo(i.updated) : '–'),
    jiraActions(a, i));
  return row;
}

// Grupos por nombre de estado. Orden: el que la persona dejó arrastrando columnas en el tablero (se recuerda por cuenta);
// los estados que no están ahí van después, por categoría (por hacer → en curso → hecho) y alfabético. Orca usa el orden de
// columnas del tablero de Jira; esto lo aproxima sin otra llamada a la API de tableros.
const JCAT_RANK = { todo: 0, doing: 1, done: 2 };
function jiraListSections(list, a) {
  const m = new Map();
  for (const i of list) (m.get(i.status) || m.set(i.status, []).get(i.status)).push(i);
  const saved = a ? pref.get(`jcolorder:${a.id}`, []) : [];
  const pos = n => { const k = saved.indexOf(n); return k < 0 ? Infinity : k; };
  return [...m.entries()].sort((x, y) => pos(x[0]) - pos(y[0])
    || JCAT_RANK[x[1][0].category] - JCAT_RANK[y[1][0].category] || x[0].localeCompare(y[0], 'es'));
}

// Después de cambiar algo en Jira (estado, asignado), la lista o el tablero abiertos se vuelven a pedir.
function jiraListRefresh(a) { if (jiraList[a.id]) jiraListLoad(a, jiraRender); }

function jiraListBody(a, st, redraw) {
  const err = st.error ? h('div', { class: 'jlerr' }, '⚠ ' + st.error, h('button', { class: 'btn', onclick: () => jiraListLoad(a, redraw) }, 'Reintentar')) : null;
  if (st.issues == null) {
    return h('div', { class: 'jlv' }, err, ...(st.loading ? Array.from({ length: 6 }, () => h('div', { class: 'jsk' }, h('i'), h('i'))) : []));
  }
  if (!st.issues.length) {
    const why = st.q.trim() ? 'Ningún issue coincide con la búsqueda.'
      : st.preset === 'keys' ? 'Ninguna sesión tiene un issue de esta cuenta vinculado.' : 'Ningún issue coincide con el filtro elegido.';
    return h('div', { class: 'jlv' }, err, st.loading ? null : h('div', { class: 'jlmsg' }, h('b', {}, 'Sin issues'), why));
  }
  const head = h('div', { class: 'jlh', 'aria-hidden': 'true' }, h('span', {}, 'Clave'), h('span', {}, 'Issue'), h('span', { class: 'c-st' }, 'Estado'),
    h('span', { class: 'c-pr' }, 'Prioridad'), h('span', { class: 'c-as' }, 'Asignado'), h('span', { class: 'c-up' }, 'Actualizado'), h('span'));
  const groups = jiraListSections(st.issues, a).flatMap(([name, items]) => {
    const open = !st.fold.has(name);
    return [h('button', { type: 'button', class: 'jlg', 'aria-expanded': String(open), onclick: () => { open ? st.fold.add(name) : st.fold.delete(name); redraw(); } },
      h('span', {}, name), h('small', {}, String(items.length)), svgIcon(ICONO_CHEV, 'cv')),
    ...(open ? items.map(i => jiraListRow(a, i)) : [])];
  });
  return h('div', { class: 'jlv' }, err, head, ...groups);
}

// ------------------------------------------------------------------ Tablero (como el de Orca)
// Una columna por estado. Las columnas se reordenan arrastrando su cabecera (o con ← → desde el teclado) y el orden se
// recuerda por cuenta; la lista usa el mismo. Soltar una tarjeta en otra columna pide pasarla a ese estado, con confirmación.
function jiraMoveColumn(a, names, from, to) {
  const order = names.filter(n => n !== from);
  order.splice(Math.max(0, Math.min(order.length, to)), 0, from);
  pref.set(`jcolorder:${a.id}`, order);
}

function jiraBoardCard(a, i) {
  const linked = jiraLinkedSessions(a, i.key);
  const labels = (i.labels || []).slice(0, 3);
  return h('div', { class: 'jbk', role: 'button', tabindex: '0', draggable: 'true', title: i.summary,
    ondragstart: e => { e.dataTransfer.setData('text/cpm-jira', i.key); e.dataTransfer.effectAllowed = 'move'; e.currentTarget.classList.add('dragging'); },
    ondragend: e => e.currentTarget.classList.remove('dragging'),
    onclick: () => jiraDetailDialog(a, i.key),
    onkeydown: e => { if (e.target === e.currentTarget && (e.key === 'Enter' || e.key === ' ')) { e.preventDefault(); jiraDetailDialog(a, i.key); } },
    oncontextmenu: e => { e.preventDefault(); jiraCardMenu(e, a, i); } },
    h('div', { class: 'hd' },
      h('div', { style: { minWidth: '0' } }, h('div', { class: 'kk' }, h('span', {}, i.key), jiraPrioText(i)), h('h3', {}, i.summary)),
      jiraActions(a, i)),
    labels.length ? h('div', { class: 'lbs' }, ...labels.map(l => h('span', {}, l)), i.labels.length > 3 ? h('span', {}, `+${i.labels.length - 3}`) : null) : null,
    h('div', { class: 'ft' }, jiraAssignee(i),
      h('span', { class: 'rt' }, linked.length ? h('span', { class: 'ss' }, '● sesión') : null, h('span', {}, i.project),
        h('span', { title: i.updated ? new Date(i.updated).toLocaleString('es-AR') : '' }, i.updated ? jiraAgo(i.updated) : ''))));
}

function jiraBoardBody(a, st, redraw) {
  if (st.issues == null || !st.issues.length) return jiraListBody(a, st, redraw); // carga, error o vacío: igual que la lista
  const sections = jiraListSections(st.issues, a);
  const names = sections.map(([n]) => n);
  const cols = sections.map(([name, items], idx) => {
    const head = h('div', { class: 'jbh', role: 'button', tabindex: '0', draggable: 'true', 'aria-label': `Columna ${name}, ${items.length} issues. Flechas izquierda y derecha para moverla.`,
      ondragstart: e => { e.dataTransfer.setData('text/cpm-jcol', name); e.dataTransfer.effectAllowed = 'move'; e.currentTarget.parentElement.classList.add('moving'); },
      ondragend: e => e.currentTarget.parentElement.classList.remove('moving'),
      onkeydown: e => {
        if (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight') return;
        e.preventDefault();
        jiraMoveColumn(a, names, name, idx + (e.key === 'ArrowLeft' ? -1 : 1));
        redraw();
        document.querySelector(`.jbh[data-col="${CSS.escape(name)}"]`)?.focus();
      } }, h('span', { class: 'jst ' + (items[0].category === 'todo' ? '' : items[0].category) }, name), h('small', {}, String(items.length)));
    head.dataset.col = name;
    const accepts = e => e.dataTransfer.types.includes('text/cpm-jira') || e.dataTransfer.types.includes('text/cpm-jcol');
    return h('section', { class: 'jbc',
      ondragover: e => { if (accepts(e)) { e.preventDefault(); e.currentTarget.classList.add('drop'); } },
      ondragleave: e => { if (!e.currentTarget.contains(e.relatedTarget)) e.currentTarget.classList.remove('drop'); },
      ondrop: e => {
        e.preventDefault(); e.currentTarget.classList.remove('drop');
        const col = e.dataTransfer.getData('text/cpm-jcol');
        if (col) { if (col !== name) { jiraMoveColumn(a, names, col, idx); redraw(); } return; }
        const it = st.issues.find(x => x.key === e.dataTransfer.getData('text/cpm-jira'));
        if (it && it.status !== name) jiraTransitionDialog(a, it.key, null, name);
      } },
    head, h('div', { class: 'jbl' }, ...items.map(i => jiraBoardCard(a, i))));
  });
  return h('div', { class: 'jbd' }, ...cols);
}
