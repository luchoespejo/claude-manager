// Panel de Jira: una sección fija abajo de la barra lateral con una entrada por cuenta, el tablero de la cuenta
// elegida (ocupa la zona principal, como si fuera una sesión) y el alta de cuentas dentro de Ajustes. Solo lectura
// por ahora. Usa h, S, api, menu, modal, confirmBox, toast, fail, icon, COLORS, settingsDialog, stGroup y stRow del
// script principal y de settings.js: solo se resuelven al llamar. El token nunca llega acá: el servidor solo dice si hay.

const jiraCss = document.createElement('style');
jiraCss.textContent = `
.center{position:relative}
.jbox{flex:none;border-bottom:1px solid var(--line);padding:2px 0 8px}
.jbox .jh{padding:6px 12px 4px;font:700 11px var(--sans);letter-spacing:.7px;text-transform:uppercase;color:var(--mute)}
.jrow{display:flex;align-items:center;gap:8px;margin:1px 6px;padding:6px 8px;border-radius:6px;cursor:pointer;border-left:3px solid transparent;font:13px var(--sans)}
.jrow:hover{background:var(--hover)}
.jrow.on{background:var(--sel);border-left-color:var(--c);font-weight:700}
.jrow i{width:8px;height:8px;border-radius:50%;background:var(--c);flex:none}
.jrow .nm{flex:1;min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.jrow .ct{font:600 11px var(--mono);color:var(--mute)}
.jrow .bad{font:600 10.5px var(--sans);color:var(--bad)}
.jadd{display:block;width:calc(100% - 12px);margin:2px 6px 0;padding:6px 8px;border:0;background:none;text-align:left;color:var(--mute);font:12.5px var(--sans);cursor:pointer;border-radius:6px}
.jadd:hover{background:var(--hover);color:var(--fg)}
.jview{display:none;position:absolute;inset:0;z-index:4;flex-direction:column;background:var(--bg)}
body.jiraon .jview{display:flex}
.jtop{flex:none;display:flex;align-items:center;gap:12px;padding:12px 18px;border-bottom:1px solid var(--line)}
.jtop .dot{width:10px;height:10px;border-radius:50%;background:var(--c)}
.jtop b{font:700 16px var(--sans)}
.jtop .site{font:12px var(--mono);color:var(--mute)}
.jtop .btn{white-space:nowrap;flex:none}
.jtop .st{font:12px var(--sans);color:var(--mute);min-width:0}
.jtop .st.ok{color:var(--ok);white-space:nowrap}.jtop .st.bad{color:var(--bad)}
.jbar{flex:none;display:flex;align-items:center;gap:8px;padding:8px 18px;border-bottom:1px solid var(--line)}
.jbar input{width:220px;flex:none}
.jbar>select{flex:1;min-width:0;max-width:260px}
.jcol{display:flex;flex-direction:column;gap:8px;min-width:0;min-height:0}
.jpk{display:flex;flex-direction:column;gap:16px;min-width:min(620px,78vw)}
.jpk .hd{display:flex;align-items:baseline;justify-content:space-between}
.jpk .hd h4{margin:0;font:600 15px var(--sans)}
.jpk .hd .cnt{font:600 13px var(--mono);color:var(--mute)}.jpk .hd .cnt b{color:var(--accent)}
.jpk .help{margin:2px 0 0;color:var(--mute);font:13px var(--sans)}
.jpk .tools{display:flex;align-items:center;gap:16px}
.jpk .tools input{flex:1;height:44px;border-radius:10px;padding:0 14px}
.jpk .tl{background:none;border:0;color:var(--accent);font:600 13px var(--sans);cursor:pointer;white-space:nowrap;padding:8px 0}
.jpl{max-height:46vh;overflow:auto;border:1px solid var(--line);border-radius:12px}
.jpl .gl{padding:8px 16px;background:var(--panel2);color:var(--mute);font:600 12px var(--sans);letter-spacing:.5px;text-transform:uppercase;position:sticky;top:0}
.jpr{position:relative;display:flex;align-items:center;gap:16px;min-height:52px;padding:0 16px;border-top:1px solid var(--line);cursor:pointer;font:14px var(--sans)}
.jpr:hover{background:var(--hover)}
.jpr.on{background:var(--sel);box-shadow:inset 3px 0 0 var(--accent)}
.jpk .jpr{flex-direction:row;gap:16px;font:14px var(--sans);color:var(--fg)}
.jpr input{position:absolute;opacity:0;width:1px;height:1px}
.jpr .cb{width:22px;height:22px;border-radius:6px;border:2px solid var(--mute);flex:none;display:flex;align-items:center;justify-content:center;color:var(--bg)}
.jpr .cb svg{opacity:0}.jpr.on .cb{background:var(--accent);border-color:var(--accent)}.jpr.on .cb svg{opacity:1}
.jpr input:focus-visible+.cb{outline:2px solid var(--fg);outline-offset:2px}
.jpr b{font:600 13px var(--mono);width:56px;flex:none}
.jpr .pn{flex:1;min-width:0;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.jpr .mt{flex:none;color:var(--mute);font:13px var(--sans)}.jpr.on .mt{color:var(--ok);font-weight:600}
.jmore{display:flex;align-items:center;justify-content:center;min-height:48px;border-top:1px solid var(--line);color:var(--accent);font:600 13px var(--sans);cursor:pointer}
.jstep{display:flex;align-items:center;gap:12px;font:13px var(--sans);color:var(--mute)}
.jstep .n{width:22px;height:22px;border-radius:50%;display:inline-flex;align-items:center;justify-content:center;font:600 12px var(--sans);border:1.5px solid var(--mute);margin-right:8px}
.jstep .ok .n{background:var(--ok);border-color:var(--ok);color:var(--bg)}.jstep .cur{color:var(--fg);font-weight:600}.jstep .cur .n{border-color:var(--accent);color:var(--accent)}
.jstep .ln{width:32px;height:1.5px;background:var(--line)}
.jacct{display:flex;align-items:center;gap:16px;padding:16px;border:1px solid var(--line);border-radius:12px;background:var(--panel2)}
.jacct .av{width:40px;height:40px;border-radius:10px;background:var(--c);color:var(--bg);font:700 17px var(--sans);display:flex;align-items:center;justify-content:center;flex:none}
.jacct small{display:block;color:var(--mute);font:13px var(--sans)}.jacct .okc{margin-left:auto;color:var(--ok);font:600 13px var(--sans)}
.jseg{display:flex;padding:3px;border:1px solid var(--line);border-radius:10px;flex:none}
.jseg button{border:0;background:none;color:var(--mute);padding:5px 14px;border-radius:7px;font:600 13px var(--sans);cursor:pointer}.jseg button.on{background:var(--sel);color:var(--fg)}
.jmsg{margin:auto;max-width:420px;text-align:center;color:var(--mute);font:13px/1.5 var(--sans)}
.jsw{display:flex;gap:8px;align-items:center;height:32px}
.jsw button{width:22px;height:22px;border-radius:50%;border:0;cursor:pointer;background:var(--c);padding:0}
.jsw button.on{outline:2px solid var(--fg);outline-offset:2px}
.jres{font:12.5px var(--sans)}.jres.ok{color:var(--ok)}.jres.bad{color:var(--bad)}
`;
document.head.append(jiraCss);

let jiraAccts = [];   // cuentas (sin token)
let jiraSel = null;   // id de la cuenta cuyo tablero está abierto
const jiraData = {};  // id -> { issues, fetchedAt, error, loading }

const jiraAgo = ms => {
  const m = Math.max(0, Math.round((Date.now() - ms) / 60000));
  if (m < 1) return 'recién';
  if (m < 60) return `hace ${m} min`;
  const hh = Math.round(m / 60);
  return hh < 24 ? `hace ${hh} h` : `hace ${Math.round(hh / 24)} d`;
};

async function jiraInit() {
  try { jiraAccts = await api('GET', '/api/jira/accounts'); } catch { jiraAccts = []; }
  jiraRender();
  await jiraEventsRefresh();
  // Precarga: si la lista guardada del filtro que cada cuenta tenía elegido pasó JIRA_FRESH, se pide ya, así al entrar a
  // Jira está lista. Solo vuelve a dibujar si esa cuenta es la que está a la vista.
  for (const a of jiraAccts) {
    if (jiraMode(a) === 'sprint' || !jiraStale(jiraListState(a))) continue;
    jiraListLoad(a, () => { if (jiraSel === a.id) jiraRender(); });
  }
  for (const a of jiraAccts) await jiraLoad(a.id);
}

async function jiraLoad(id, refresh) {
  const d = jiraData[id] = { ...(jiraData[id] || {}), loading: true };
  jiraRender();
  try {
    const r = await api('GET', `/api/jira/accounts/${id}/issues${refresh ? '?refresh=1' : ''}`);
    jiraData[id] = { issues: r.issues || [], fetchedAt: r.fetchedAt, error: r.error || '' };
  } catch (e) { jiraData[id] = { issues: d.issues || [], fetchedAt: d.fetchedAt, error: String(e.message || e) }; }
  jiraRender();
}

async function jiraReload() {
  try { jiraAccts = await api('GET', '/api/jira/accounts'); } catch (e) { fail(e); }
  if (jiraSel && !jiraAccts.some(a => a.id === jiraSel)) jiraSel = null;
  jiraRender();
}

function jiraOpen(id) {
  jiraSel = id;
  pbHide(); // la bandeja de PRs y el tablero de Jira ocupan la misma zona
  document.activeElement?.blur?.(); // que lo que se escriba no caiga en la terminal que quedó atrás
  if (!jiraData[id]?.fetchedAt && !jiraData[id]?.loading) jiraLoad(id); else jiraRender();
  if (jiraData[id]?.fetchedAt && Date.now() - jiraData[id].fetchedAt > 120000) jiraLoad(id);
}

// Un workspace ve Jira (Panel de Jira y pestaña de tarjeta) solo si alguna cuenta lo tiene asignado: Ajustes › Cuentas de Jira › Workspaces.
const jiraAcctsOf = ws => jiraAccts.filter(a => (a.workspaces || []).includes(ws));
let jiraShownWs = null; // workspace con el que se armó el panel: renderRight lo rearma al cambiar de workspace

const jiraActive = d => (d?.issues || []).filter(i => i.category !== 'done').length;

function jiraRender() {
  const box = document.getElementById('jirabox'), view = document.getElementById('jiraview');
  if (!box || !view) return;
  // El panel queda siempre arriba a la izquierda (como «Tareas» en Orca), con todas las cuentas: no depende del workspace activo.
  // La asignación de cuentas a workspaces sigue valiendo para la pestaña de tarjeta de cada sesión (jira-sesion.js).
  jiraShownWs = activeWs();
  const accts = jiraAccts;
  if (jiraSel && !accts.some(a => a.id === jiraSel)) jiraSel = null;
  if (!accts.length) {
    document.body.classList.remove('jiraon'); view.replaceChildren();
    box.replaceChildren(h('div', { class: 'jh' }, 'Jira'), h('button', { class: 'jadd', onclick: () => settingsDialog('jira') }, '+ Conectar Jira'));
    return;
  }
  box.replaceChildren(h('div', { class: 'jh' }, 'Jira'),
    jiraEv.unseen ? h('div', { class: 'jnew', onclick: () => jiraEventsDialog() }, `${jiraEv.unseen} ${jiraEv.unseen === 1 ? 'novedad' : 'novedades'} de Jira`) : null,
    ...accts.map(a => {
      const d = jiraData[a.id];
      const unseen = (jiraEv.events || []).filter(e => !e.seen && e.account === a.id).length;
      const right = d?.error ? h('span', { class: 'bad', title: d.error }, '⚠')
        : unseen ? h('span', { class: 'ct', style: { color: 'var(--warn)' }, title: `${unseen} novedades` }, `● ${unseen}`) : h('span', { class: 'ct' }, d?.fetchedAt ? String(jiraActive(d)) : '');
      return h('div', { class: 'jrow' + (jiraSel === a.id ? ' on' : ''), style: { '--c': a.color }, title: a.site, onclick: () => jiraOpen(a.id) },
        h('i'), h('span', { class: 'nm' }, a.name), right);
    }));
  // Agregar otra cuenta se hace en Ajustes → Jira: acá ocupaba una línea fija del panel.
  document.body.classList.toggle('jiraon', !!jiraSel);
  if (jiraSel) jiraBoard(view, jiraAccts.find(a => a.id === jiraSel));
}

// Modo de la vista: Lista (la de Orca), Tablero (columnas por categoría, con arrastre) o Sprint. «foco» era el modo que la
// lista reemplazó: quien lo tenía guardado cae en la lista.
const jiraMode = a => { const m = pref.get(`jmode:${a.id}`, 'lista'); return m === 'tablero' || m === 'sprint' ? m : 'lista'; };

function jiraBoard(view, a) {
  const d = jiraData[a.id] || {};
  const st = jiraListState(a);
  const mode = jiraMode(a);
  const redraw = () => jiraBoard(view, a);
  const reload = () => jiraListLoad(a, redraw);
  // Al cambiar de filtro: si lo guardado sirve se muestra sin consultar. Si había una consulta en curso (de otro filtro)
  // se pide de nuevo igual, así su respuesta se descarta y no pisa la lista nueva.
  const refetch = () => st.loading || st.issues == null || jiraStale(st) ? reload() : redraw();
  // Rearmar la vista se lleva el foco del buscador: se recuerda para devolverlo con el cursor donde estaba.
  const f = document.activeElement;
  const typing = f && f.classList?.contains('jq') && view.contains(f) ? [f.selectionStart, f.selectionEnd] : null;
  const status = d.error ? h('span', { class: 'st bad' }, '⚠ ' + d.error)
    : d.loading && !d.fetchedAt ? h('span', { class: 'st' }, 'Cargando…')
    : h('span', { class: 'st ok' }, '● conectada');
  const top = h('div', { class: 'jtop', style: { '--c': a.color } }, h('i', { class: 'dot' }), h('b', {}, a.name), h('span', { class: 'site' }, a.site.replace('https://', '')), status,
    st.fetchedAt && mode !== 'sprint' ? h('span', { class: 'st', style: { whiteSpace: 'nowrap' } }, `actualizado ${jiraAgo(st.fetchedAt)}`) : null,
    h('div', { class: 'grow' }),
    h('button', { class: 'btn', title: 'Volver a consultar Jira', onclick: () => { jiraLoad(a.id, true); if (mode === 'sprint') jiraSprintLoad(a, redraw, true); else reload(); } }, st.loading || d.loading ? 'Actualizando…' : 'Actualizar'),
    h('button', { class: 'btn', onclick: () => settingsDialog('jira') }, 'Cuenta'),
    h('button', { class: 'btn', onclick: () => { jiraSel = null; jiraRender(); } }, 'Volver a las sesiones'));
  if (d.error && !(d.issues || []).length && !(st.issues || []).length) {
    view.replaceChildren(top, h('div', { class: 'jmsg' }, d.error, h('br'), h('br'), h('button', { class: 'primary', onclick: () => settingsDialog('jira') }, 'Revisar la cuenta')));
    return;
  }
  const seg = h('div', { class: 'jseg', role: 'group', 'aria-label': 'Vista' }, ...[['lista', 'Lista'], ['tablero', 'Tablero'], ['sprint', 'Sprint']].map(([m, t]) =>
    h('button', { class: mode === m ? 'on' : '', 'aria-pressed': String(mode === m), onclick: () => { pref.set(`jmode:${a.id}`, m); redraw(); } }, t)));
  if (mode === 'sprint') {
    view.replaceChildren(top, h('div', { class: 'jbar' }, seg, ...jiraSprintControls(a, redraw)), jiraSprintBody(a, redraw));
    return;
  }
  // Lista y Tablero muestran lo mismo: lo que trae el filtro elegido. Se pide la primera vez o si lo que hay pasó
  // JIRA_FRESH (y jiraListLoad vuelve a dibujar enseguida, con lo guardado a la vista mientras llega lo nuevo).
  if ((st.issues == null || jiraStale(st)) && !st.loading && !st.error) { reload(); return; }
  const search = h('input', { type: 'search', class: 'jq', placeholder: 'Buscar texto, clave o número', value: st.q, spellcheck: 'false', 'aria-label': 'Buscar issues' });
  search.addEventListener('input', () => { st.q = search.value; clearTimeout(st.timer); st.timer = setTimeout(reload, 350); });
  const tabs = h('div', { class: 'jtabs', role: 'tablist', 'aria-label': 'Filtro' }, ...JPRESETS.map(([k, t]) =>
    h('button', { role: 'tab', class: st.preset === k ? 'on' : '', 'aria-selected': String(st.preset === k),
      onclick: () => { if (st.preset === k) return; st.preset = k; pref.set(`jpreset:${a.id}`, k); jiraFromCache(a, st); st.fold.clear(); refetch(); } },
    t, k === 'keys' ? h('small', {}, String(jiraLinkedKeys(a).length)) : null)), search);
  const noSprint = st.preset === 'keys';
  const sprint = h('label', { class: 'jchk' + (noSprint ? ' off' : ''), title: noSprint ? 'No aplica a los issues con sesión' : 'Solo los issues de los sprints abiertos' },
    h('input', { type: 'checkbox', checked: st.sprint && !noSprint, disabled: noSprint, onchange: e => { st.sprint = e.target.checked; pref.set(`jsprint:${a.id}`, st.sprint); jiraFromCache(a, st); refetch(); } }), 'Sprint actual');
  const n = (st.issues || []).length;
  const sub = h('div', { class: 'jsubh' }, h('span', { class: 'lbl' }, 'Issues de Jira'), h('div', { class: 'mid' }, seg, sprint),
    h('span', { class: 'cnt', 'aria-live': 'polite' }, st.loading ? 'Cargando…' : `${n} ${n === 1 ? 'mostrado' : 'mostrados'}`));
  const body = mode === 'tablero' ? jiraBoardBody(a, st, redraw) : jiraListBody(a, st, redraw);
  view.replaceChildren(top, tabs, sub, body);
  if (typing) { const s2 = view.querySelector('input.jq'); s2.focus(); s2.setSelectionRange(...typing); }
}


// ------------------------------------------------------------------ Ajustes › Cuentas de Jira
function jiraPanel() {
  const root = h('div', { class: 'st-stack' });
  let editing = null; // cuenta que se edita, o null si es una nueva
  let color = COLORS[0];
  let step2 = null; // paso 2 del alta: { user, list, on } con los proyectos para elegir
  const f = {
    name: h('input', { placeholder: 'Mi empresa', maxlength: '40' }),
    site: h('input', { placeholder: 'https://empresa.atlassian.net', spellcheck: 'false' }),
    email: h('input', { placeholder: 'tu correo de Atlassian', type: 'email', spellcheck: 'false' }),
    token: h('input', { type: 'password', autocomplete: 'off', placeholder: 'Token de API', spellcheck: 'false' }),
  };
  const res = h('div', { class: 'jres' });
  const swatches = h('div', { class: 'jsw' });
  const paintSw = () => swatches.replaceChildren(...COLORS.map(c => h('button', { type: 'button', class: c === color ? 'on' : '', style: { '--c': c }, title: c, onclick: () => { color = c; paintSw(); } })));

  const load = a => {
    editing = a; color = a?.color || COLORS[(jiraAccts.length) % COLORS.length];
    f.name.value = a?.name || ''; f.site.value = a?.site || ''; f.email.value = a?.email || ''; f.token.value = '';
    f.token.placeholder = a ? (a.hasToken ? 'Dejalo vacío para conservar el token' : 'Token de API') : 'Token de API';
    step2 = null; res.textContent = ''; res.className = 'jres'; paintSw(); paint();
  };
  const body = () => ({ name: f.name.value, color, site: f.site.value, email: f.email.value, ...(f.token.value ? { token: f.token.value } : {}) });
  const test = async () => {
    res.className = 'jres'; res.textContent = 'Probando…';
    try {
      const r = await api('POST', editing ? `/api/jira/accounts/${editing.id}/test` : '/api/jira/test', body());
      res.className = 'jres ' + (r.ok ? 'ok' : 'bad');
      res.textContent = r.ok ? `✓ Conectado como ${r.user}${r.projects ? ` · ${r.projects} proyectos` : ''}` : r.error;
    } catch (e) { res.className = 'jres bad'; res.textContent = String(e.message || e); }
  };
  // Cuenta nueva, paso 1: probar la conexión y traer los proyectos. Todavía no se guarda nada.
  const next = async () => {
    res.className = 'jres'; res.textContent = 'Conectando…';
    try {
      const r = await api('POST', '/api/jira/projects', body());
      if (!r.ok) { res.className = 'jres bad'; res.textContent = r.error; return; }
      // Por defecto, solo los proyectos donde ya tenés tarjetas; si no tenés ninguna, todos.
      const mine = r.list.filter(p => p.mine > 0);
      step2 = { user: r.user, list: r.list, on: new Set((mine.length ? mine : r.list).map(p => p.key)) };
      res.textContent = ''; paint();
    } catch (e) { res.className = 'jres bad'; res.textContent = String(e.message || e); }
  };
  const save = async () => {
    try {
      if (editing) await api('PATCH', `/api/jira/accounts/${editing.id}`, body());
      else await api('POST', '/api/jira/accounts', { ...body(), workspaces: [activeWs()], hidden: step2 ? step2.list.filter(p => !step2.on.has(p.key)).map(p => p.key) : [] });
      toast('Cuenta guardada', 'var(--ok)');
      const was = editing?.id;
      await jiraReload();
      if (was) delete jiraData[was];
      load(null);
      for (const a of jiraAccts) if (!jiraData[a.id]) jiraLoad(a.id);
    } catch (e) { fail(e); }
  };
  const remove = async a => {
    if (!(await confirmBox(`¿Quitar la cuenta "${a.name}"? Se borra el token guardado en esta PC; en Jira no cambia nada.`, 'Quitar cuenta', { danger: true }))) return;
    try { await api('DELETE', `/api/jira/accounts/${a.id}`); delete jiraData[a.id]; await jiraReload(); load(null); } catch (e) { fail(e); }
  };

  const paint = () => {
    const list = jiraAccts.length ? stGroup('Cuentas conectadas', ...jiraAccts.map(a =>
      h('div', { class: 'st-row' }, h('i', { class: 'sw', style: { background: a.color, width: '10px', height: '10px', borderRadius: '50%', flex: 'none' } }),
        h('div', { class: 'tx' }, h('b', {}, a.name), h('small', {}, `${a.site.replace('https://', '')} · ${a.email}${a.hasToken ? '' : ' · sin token'}`)),
        h('div', { class: 'ctl' }, h('button', { class: 'btn', onclick: () => jiraWorkspacesDialog(a) }, (a.workspaces || []).length ? `Workspaces · ${a.workspaces.length}` : 'Workspaces · ninguno'), h('button', { class: 'btn', onclick: () => jiraProjectsDialog(a) }, (a.hidden || []).length ? `Proyectos · ${a.hidden.length} ocultos` : 'Proyectos'), h('button', { class: 'btn', onclick: () => load(a) }, 'Editar'), h('button', { class: 'btn', onclick: () => remove(a) }, 'Quitar'))))) : null;
    if (step2 && !editing) {
      const chk = '<svg width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M2.5 6.5l2.5 2.5 4.5-5.5"/></svg>';
      root.replaceChildren(stGroup('Agregar una cuenta de Jira', h('div', { class: 'jfrm wiz' },
        h('div', { class: 'jstep' }, h('span', { class: 'ok' }, h('span', { class: 'n', html: chk }), 'Conexión'), h('span', { class: 'ln' }), h('span', { class: 'cur' }, h('span', { class: 'n' }, '2'), 'Proyectos')),
        h('div', { class: 'jacct', style: { '--c': color } }, h('span', { class: 'av' }, (f.name.value || '?')[0].toUpperCase()),
          h('div', {}, h('b', {}, f.name.value), h('small', {}, f.site.value.replace(/^https?:\/\//, ''))), h('span', { class: 'okc' }, `Conectada como ${step2.user}`),
          h('button', { class: 'btn', onclick: () => { step2 = null; paint(); } }, 'Editar')),
        jiraPicker(step2.list, step2.on),
        h('div', { class: 'st-actions' }, h('button', { class: 'primary', onclick: save }, 'Guardar cuenta'), h('button', { class: 'btn', onclick: () => load(null) }, 'Cancelar')))));
      return;
    }
    const form = stGroup(editing ? `Editar ${editing.name}` : 'Agregar una cuenta de Jira', h('div', { class: 'jfrm' },
      h('div', { class: 'r2' }, h('label', {}, 'Nombre de la cuenta', f.name), h('label', {}, 'Color en las listas', swatches)),
      h('div', { class: 'r2' }, h('label', {}, 'Sitio de Jira', f.site), h('label', {}, 'Correo de Atlassian', f.email)),
      h('label', {}, 'Token de API', f.token),
      h('small', { class: 'st-hint' }, 'Se crea en id.atlassian.com › Seguridad › Tokens de API. Se guarda solo en esta PC (~/privado/jira, permisos 600) y no se vuelve a mostrar.'),
      res,
      h('div', { class: 'st-actions' }, h('button', { class: 'btn', onclick: test }, 'Probar conexión'),
        editing ? h('button', { class: 'primary', onclick: save }, 'Guardar') : h('button', { class: 'primary', onclick: next }, 'Siguiente: elegir proyectos'),
        editing ? h('button', { class: 'btn', onclick: () => load(null) }, 'Cancelar') : null)));
    root.replaceChildren(...[list, form].filter(Boolean));
  };
  load(null);
  return root;
}
