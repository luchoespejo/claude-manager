// Orquestador: tablero de workers (bajo la terminal), campos de "nueva sesión" y editor de reglas y roles.
// Usa lo que define index.html (S, h, api, modal, toast, fail, select, viewer, diffPre, confirmBox...),
// siempre en tiempo de llamada: este archivo se carga antes que el script principal.

const JOB_TXT = { queued: 'en cola', running: 'trabajando', waiting: 'espera tu permiso', done: 'terminó', failed: 'falló', cancelled: 'cancelado', timeout: 'tiempo agotado', interrupted: 'interrumpido' };
const JOB_COLOR = { queued: 'var(--dim)', running: 'var(--accent)', waiting: 'var(--warn)', done: 'var(--ok)', failed: 'var(--bad)', cancelled: 'var(--dim)', timeout: 'var(--bad)', interrupted: 'var(--warn)' };
const jobsOf = sid => (S.jobs || []).filter(j => j.orch === sid);
const jobActive = j => j.status === 'running' || j.status === 'waiting';
const jobSettled = j => !['queued', 'running', 'waiting'].includes(j.status);
const jobPending = j => (j.pending || []).length > 0;
const jobConflict = j => (j.conflict || []).length > 0;
const jobDiscardable = j => !!j.worktree && !j.applied && !j.discarded && !j.integrated && jobSettled(j);
const runsOf = sid => (S.runs || []).filter(r => r.orch === sid);
const short = (s, n) => { s = String(s || '').replace(/\s+/g, ' ').trim(); return s.length > n ? s.slice(0, n - 1) + '…' : s; };
const fmtCost = c => c ? '$' + c.toFixed(c < 0.1 ? 3 : 2) : '';

const orchStyle = document.createElement('style');
orchStyle.textContent = `
.pane.bside{display:grid;grid-template-columns:minmax(0,1fr) 5px var(--boardw,50%);grid-template-rows:auto minmax(0,1fr)}
.pane.bside>.phd{grid-column:1/-1}
.pane.bside>.bgrip{width:5px;height:auto;cursor:col-resize}
.pane.bside>.board{height:auto;border-top:0}
.pane.bside .board.shut .bbody{display:flex}
.bseg{display:inline-flex;border:1px solid var(--line);border-radius:6px;overflow:hidden;flex:none}
.bseg button{border:0;background:transparent;color:var(--mute);padding:2px 7px;display:flex;align-items:center;cursor:pointer}
.bseg button.on{background:var(--accent);color:var(--on-accent,#fff)}
.bseg button:not(.on):hover{background:var(--panel2);color:var(--fg)}
.bgrip{height:5px;flex:none;cursor:row-resize;background:var(--line);margin:0;position:relative}
.bgrip:hover,.bgrip.drag{background:var(--accent)}
.board{height:var(--boardh,300px);flex:none;display:flex;flex-direction:column;background:var(--bg);min-height:0;border-top:1px solid var(--line)}
.board.shut{height:auto}
.board.shut .bbody{display:none}
.bask{display:flex;flex-direction:column;max-height:30vh;overflow:auto;flex:none}
.bask:empty{display:none}
.bq{display:flex;align-items:center;gap:8px;padding:5px 10px;background:color-mix(in srgb,var(--warn) 14%,var(--panel));border-top:1px solid var(--warn);font:12px var(--sans)}
.bq b{flex:none;color:var(--fg)}
.bq .qs{flex:1;min-width:0;font:11.5px var(--mono);color:var(--fg);white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.bq button{flex:none;font:600 11.5px var(--sans);border-radius:6px;padding:3px 10px;cursor:pointer;border:1px solid var(--line);background:var(--panel2);color:var(--fg)}
.bq .ok{background:var(--ok);border-color:var(--ok);color:var(--on-accent)}
.bh{height:30px;flex:none;display:flex;align-items:center;gap:10px;padding:0 10px;background:var(--panel);font:600 12px var(--sans);color:var(--mute);user-select:none}
.bh b{color:var(--fg)}
.bh .pill{font:700 10.5px var(--mono);border:1px solid var(--line);border-radius:10px;padding:1px 7px}
.bh .pill.warn{color:var(--warn);border-color:var(--warn)}
.bbody{flex:1;min-height:0;display:flex}
.bmain{flex:1;min-width:0;overflow:auto;position:relative;user-select:none}
.bcv{position:relative}
.bcv svg{position:absolute;left:0;top:0;pointer-events:none;overflow:visible}
.bcv path{fill:none;stroke-width:1.6}
.bcv path.run{stroke-dasharray:6 6;animation:bflow 1s linear infinite}
@keyframes bflow{to{stroke-dashoffset:-12}}
.onode{position:absolute;display:flex;flex-direction:column;justify-content:center;gap:2px;padding:6px 10px;border:1px solid var(--line);border-radius:10px;background:var(--panel2);font:600 12px var(--sans)}
.onode small{color:var(--mute);font:500 11px var(--sans)}
.jn{position:absolute;display:flex;flex-direction:column;gap:3px;padding:7px 9px;border:1px solid var(--line);border-left:3px solid var(--jc);border-radius:9px;background:var(--panel);cursor:pointer;overflow:hidden}
.jn:hover{background:var(--panel2)}
.jn.sel{outline:1px solid var(--accent)}
.jn .jt{display:flex;align-items:center;gap:6px;font:700 12.5px var(--sans);min-width:0}
.jn .jt span{overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.jn .jt em{font:600 10px var(--mono);color:var(--mute);font-style:normal;margin-left:auto;flex:none;border:1px solid var(--line);border-radius:5px;padding:0 4px}
.jn .jd{width:8px;height:8px;border-radius:50%;background:var(--jc);flex:none}
.jn.running .jd{animation:bpulse 1.2s ease-in-out infinite}
@keyframes bpulse{50%{opacity:.35}}
.jn .js{font:500 11.5px var(--mono);color:var(--jc);white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.jn .jm{font:500 10.5px var(--mono);color:var(--mute);white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.jn .ja{display:flex;gap:5px;align-items:center;margin-top:1px}
.jn .ja button{height:22px;padding:0 8px;border-radius:5px;border:1px solid var(--line);background:var(--panel2);font:700 11px var(--sans);cursor:pointer}
.jn .ja .ok{background:var(--ok);color:var(--on-accent);border-color:var(--ok)}
.jn .ja .no{color:var(--bad);border-color:var(--bad)}
.brun{display:flex;align-items:center;gap:8px;padding:5px 10px;background:var(--panel2);border-top:1px solid var(--line);font:600 11.5px var(--mono);color:var(--mute);white-space:nowrap}
.brun .rp{overflow:hidden;text-overflow:ellipsis;min-width:0}
.brun b{color:var(--fg)}
.bempty{padding:20px 24px;color:var(--mute);line-height:1.5;user-select:text;display:flex;flex-direction:column;gap:14px}
.bempty h4{margin:0;color:var(--fg);font:700 14px var(--sans)}
.bsteps{display:grid;grid-template-columns:repeat(auto-fit,minmax(150px,1fr));gap:10px}
.bstep{border:1px solid var(--line);border-radius:10px;padding:10px 12px;background:var(--panel);font:12.5px/1.45 var(--sans)}
.bstep b{display:flex;align-items:center;gap:8px;color:var(--fg);font:700 12.5px var(--sans);margin-bottom:4px}
.bstep b i{width:20px;height:20px;border-radius:50%;background:var(--accent);color:var(--on-accent);display:inline-grid;place-items:center;font:700 11px var(--mono);font-style:normal}
.bgh{position:absolute;left:8px;font:700 10.5px var(--sans);letter-spacing:.06em;text-transform:uppercase;color:var(--mute);white-space:nowrap}
.bgh span{font-weight:500;text-transform:none;letter-spacing:0;margin-left:6px}
.bsum{display:flex;align-items:center;gap:12px;font:600 12px var(--sans);color:var(--mute);min-width:0;overflow:hidden;white-space:nowrap}
.bsum span{display:inline-flex;align-items:center;gap:5px}
.bsum i{width:8px;height:8px;border-radius:50%;background:var(--c)}
.bsum .ask{color:var(--warn);font-weight:700}
.bnote{padding:6px 12px;background:var(--panel);border-top:1px solid var(--line);font:12px/1.4 var(--sans);color:var(--mute)}
.brun .rt{font:700 12px var(--sans);color:var(--fg)}
.bdr{width:min(360px,45%);flex:none;border-left:1px solid var(--line);background:var(--panel);overflow:auto;padding:10px 12px;display:flex;flex-direction:column;gap:9px;user-select:text}
.bdr>*{flex:none}
.bdr h5{margin:0;font:700 13px var(--sans);display:flex;align-items:center;gap:7px}
.bdr .k{font:700 10.5px var(--sans);text-transform:uppercase;letter-spacing:.5px;color:var(--mute)}
.bdr pre{margin:0;white-space:pre-wrap;word-break:break-word;font:12px/1.45 var(--mono);color:var(--fg);max-height:170px;overflow:auto;background:var(--bg);border:1px solid var(--line);border-radius:6px;padding:6px 8px}
.bdr .ev{font:11.5px/1.4 var(--mono);color:var(--mute)}
.bdr .ev b{font-weight:700}
.bdr .now{border-left:3px solid var(--accent);background:var(--bg);border-radius:0 6px 6px 0;padding:7px 10px;font:12.5px/1.45 var(--sans);display:flex;flex-direction:column;gap:3px}
.bdr .now b{font-weight:700}
.bdr .chp{display:flex;flex-wrap:wrap;gap:4px}
.bdr .chp span{font:600 10.5px var(--sans);color:var(--mute);border:1px solid var(--line);border-radius:10px;padding:1px 7px;background:var(--bg)}
.bdr .dsec{display:flex;flex-direction:column;gap:4px}
.bdr .stps{display:flex;flex-direction:column;gap:2px}
.bdr .stp{display:flex;gap:7px;font:11.5px/1.4 var(--mono);min-width:0}
.bdr .stp b{flex:none;width:74px;color:var(--accent);font:700 11px var(--sans)}
.bdr .stp.say b{color:var(--mute)}
.bdr .stp span{flex:1;min-width:0;word-break:break-word;color:var(--fg)}
.bdr details>summary{cursor:pointer;font:700 10.5px var(--sans);text-transform:uppercase;letter-spacing:.5px;color:var(--mute);margin-bottom:4px}
.bdr .row{display:flex;flex-wrap:wrap;gap:6px}
.bdr .fl{font:11.5px var(--mono);color:var(--fg);word-break:break-all}
.lib .it{border:1px solid var(--line);border-radius:8px;padding:8px;display:flex;flex-direction:column;gap:6px;background:var(--panel2)}
.lib .r2{display:flex;gap:6px;flex-wrap:wrap;align-items:center}
.lib textarea{min-height:90px;resize:vertical;font:12px/1.45 var(--mono)}
.lib input[type=number]{width:84px}
`;
document.head.append(orchStyle);

// ------------------------------------------------------------------ tablero
const BOARDS = new Map();
const NW = 224, NH = 92, GX = 16, TOP = 64, ROWGAP = 44;

function boardOf(s) {
  let b = BOARDS.get(s.id);
  if (b) return b;
  const main = h('div', { class: 'bmain' }), drawer = h('div', { class: 'bdr' });
  const head = h('div', { class: 'bh' }), ask = h('div', { class: 'bask' }), runbar = h('div', { style: { display: 'contents' } });
  const el = h('div', { class: 'board' + (pref.get('boardShut', false) ? ' shut' : '') }, head, ask, h('div', { class: 'bbody', style: { flexDirection: 'column' } }, runbar, h('div', { style: { flex: '1', minHeight: '0', display: 'flex' } }, main, drawer)));
  b = { el, head, ask, runbar, main, drawer, sel: null, w: 0 };
  new ResizeObserver(() => { if (b.main.clientWidth !== b.w) requestAnimationFrame(() => paintBoard(sessionById(s.id))); }).observe(main);
  BOARDS.set(s.id, b);
  return b;
}

// La terminal cambia de tamaño cuando el tablero se mueve o se agranda: hay que reajustarla.
function refit(s) { requestAnimationFrame(() => { const t = typeof T !== 'undefined' ? T.get(s.id) : null; if (t && typeof fitTerm === 'function') fitTerm(t); }); }

// El divisor entre terminal y tablero: arrastrarlo cambia la altura del tablero (se recuerda).
function boardGrip(s) {
  const b = boardOf(s);
  const apply = px => { b.el.style.setProperty('--boardh', px + 'px'); };
  apply(pref.get('boardh', 300));
  const grip = h('div', { class: 'bgrip', title: 'Arrastrá para cambiar el tamaño del tablero' });
  grip.addEventListener('mousedown', e => {
    e.preventDefault();
    const pane = grip.parentElement, side = pane.classList.contains('bside');
    const startY = e.clientY, startX = e.clientX, start = side ? b.el.offsetWidth : b.el.offsetHeight;
    grip.classList.add('drag');
    const move = ev => {
      if (side) {
        const v = Math.max(360, Math.min(pane.clientWidth - 300, start + (startX - ev.clientX)));
        pane.style.setProperty('--boardw', v + 'px'); pref.set('boardw', Math.round(v));
      } else {
        const max = pane.clientHeight - 140;
        const v = Math.max(110, Math.min(max, start + (startY - ev.clientY)));
        apply(v); pref.set('boardh', Math.round(v));
      }
      refit(s);
    };
    const up = () => { grip.classList.remove('drag'); window.removeEventListener('mousemove', move); window.removeEventListener('mouseup', up); };
    window.addEventListener('mousemove', move); window.addEventListener('mouseup', up);
  });
  return grip;
}

function nodePos(n, W) {
  // Los workers van en filas bajo el orquestador, centradas.
  const cols = Math.max(1, Math.floor((W - GX) / (NW + GX)));
  return i => {
    const row = Math.floor(i / cols), inRow = Math.min(cols, n - row * cols), c = i % cols;
    const x0 = (W - (inRow * NW + (inRow - 1) * GX)) / 2;
    return [Math.max(GX / 2, x0) + c * (NW + GX), TOP + row * (NH + ROWGAP)];
  };
}

async function stopAll(s, n) {
  if (!(await confirmBox(`¿Parar ${n} ${n === 1 ? 'worker' : 'workers'} y frenar al orquestador? Lo que ya hicieron queda en su copia aislada: no se aplica a tus repos ni se pierde.`, 'Parar todo', { danger: true }))) return;
  try { const r = await api('POST', `/api/orch/${s.id}/stop`); toast(`Orquestación parada: ${r.stopped} ${r.stopped === 1 ? 'worker cortado' : 'workers cortados'}`, 'var(--warn)'); } catch (e) { fail(e); }
}

function paintBoard(s) {
  if (!s || !s.orchestrator) return;
  const b = BOARDS.get(s.id);
  if (!b || !b.el.isConnected) return;
  const cfg = s.orchestrator, jobs = jobsOf(s.id);
  const W = Math.max(300, b.main.clientWidth - 2);
  b.w = b.main.clientWidth;
  const active = jobs.filter(jobActive).length, queued = jobs.filter(j => j.status === 'queued').length;
  const waiting = jobs.filter(jobPending).length;

  // Con monitor ancho conviene el tablero a la derecha de la terminal en vez de debajo. Se recuerda.
  const side = pref.get('boardSide', false), pane = b.el.parentElement;
  if (pane && pane.classList.contains('pane') && pane.classList.contains('bside') !== side) { pane.classList.toggle('bside', side); refit(s); }
  if (pane && side) pane.style.setProperty('--boardw', pref.get('boardw', 900) + 'px');

  b.head.replaceChildren(
    h('button', { class: 'ib', title: 'Mostrar u ocultar el tablero', onclick: () => { const v = !b.el.classList.contains('shut'); b.el.classList.toggle('shut', v); pref.set('boardShut', v); } }, b.el.classList.contains('shut') ? '▸' : '▾'),
    h('b', { title: 'Un orquestador reparte tareas entre workers (sesiones de claude que trabajan en copias aisladas del proyecto) y junta lo que hacen.' }, 'Orquestación'),
    jobs.length ? h('div', { class: 'bsum', title: `Límites: ${cfg.maxParallel} a la vez, ${cfg.maxTotal} en total` },
      ...[['trabajando', active, 'var(--accent)'], ['en cola', queued, 'var(--dim)'], ['listos', jobs.filter(j => j.status === 'done').length, 'var(--ok)'], ['con problemas', jobs.filter(j => ['failed', 'timeout', 'interrupted'].includes(j.status)).length, 'var(--bad)']]
        .filter(x => x[1]).map(([l, n, c]) => h('span', { style: { '--c': c } }, h('i'), `${n} ${l}`)),
      waiting ? h('span', { class: 'ask' }, `⚠ ${waiting} ${waiting === 1 ? 'espera' : 'esperan'} tu permiso`) : null)
      : h('span', { class: 'muted' }, `hasta ${cfg.maxParallel} workers a la vez`),
    h('div', { class: 'grow' }),
    h('div', { class: 'bseg', title: 'Dónde va el tablero respecto de la terminal' },
      ...[[false, 'Debajo de la terminal', '<rect x="1.5" y="2" width="13" height="12" rx="1.5"/><path d="M1.5 9.5h13" /><rect x="2" y="10" width="12" height="3.5" fill="currentColor" stroke="none"/>'],
          [true, 'A la derecha de la terminal (útil en monitor ancho)', '<rect x="1.5" y="2" width="13" height="12" rx="1.5"/><path d="M9 2v12"/><rect x="9.5" y="2.5" width="5" height="11" fill="currentColor" stroke="none"/>']]
        .map(([v, tip, d]) => { const bt = h('button', { class: side === v ? 'on' : '', title: tip, onclick: () => { pref.set('boardSide', v); paintBoard(sessionById(s.id)); } }); bt.innerHTML = `<svg width="15" height="15" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.3">${d}</svg>`; return bt; })),
    active + queued ? h('button', { class: 'btn danger', title: 'Corta los workers en curso y en cola, y le pide al orquestador que deje de lanzar otros. Lo que ya hicieron queda en su copia: no se aplica ni se pierde.', onclick: () => stopAll(s, active + queued) }, 'Parar todo') : null,
    jobs.some(j => jobSettled(j) && (!j.worktree || j.applied || j.discarded)) ? h('button', { class: 'btn', title: 'Saca del tablero los workers ya aplicados, descartados o sin cambios', onclick: () => clearJobs(s) }, 'Limpiar terminados') : null);

  // Los permisos pendientes viven fuera del cuerpo del tablero: se ven y se contestan con el tablero plegado.
  b.ask.replaceChildren(...jobs.flatMap(j => (j.pending || []).map(ap => h('div', { class: 'bq' },
    h('b', {}, j.name), h('span', { class: 'qs', title: ap.summary }, ap.summary),
    h('button', { class: 'ok', onclick: () => answerJob(j, ap, true) }, 'Permitir'),
    // Solo si el comando es simple: un encadenado o una sustitución nunca se deja permitido de forma permanente.
    ap.pattern ? h('button', { class: 'ok', title: `Permite siempre «${ap.pattern} …» en este orquestador`, onclick: () => answerJob(j, ap, true, true) }, 'Permitir siempre') : null,
    h('button', { class: 'no', onclick: () => answerJob(j, ap, false) }, 'Denegar')))));

  b.runbar.replaceChildren(...runsOf(s.id).map(r => h('div', { class: 'brun' },
    h('span', {}, '⎇'), h('span', { class: 'rt', title: 'Los workers trabajan en copias aisladas; acá se juntan sus cambios. Tu rama no se toca hasta que apliques.' }, 'Cambios reunidos'), h('span', { class: 'rp', title: r.repo }, 'en ' + base(r.repo)),
    h('span', { class: 'rp' }, `${(r.files || []).length} ${(r.files || []).length === 1 ? 'archivo' : 'archivos'}${r.stat ? ' · ' + r.stat : ''}`), h('div', { class: 'grow' }),
    h('button', { class: 'btn', onclick: () => showRunDiff(r) }, 'Ver cambios'),
    h('button', { class: 'primary', title: 'Deja el trabajo como una rama del repo y no toca la rama que tenés abierta. Nunca hace push.', onclick: () => runDeliver(r) }, 'Dejar como rama'),
    h('button', { class: 'btn', title: 'Une todo a la rama actual del repo. Nunca hace push.', onclick: () => runApply(r) }, 'Aplicar a mi rama'),
    h('button', { class: 'btn danger', title: 'Borra la rama de este run y las copias de los workers.', onclick: () => runDiscard(r) }, 'Descartar todo'))));

  const nodes = [], edges = [];
  const ox = (W - 220) / 2;
  nodes.push(h("div", { class: "onode", style: { left: ox + 'px', top: '4px', width: '220px', height: '46px', borderColor: 'var(--accent)' } },
    h('span', {}, '◆ ' + s.name), h('small', {}, `orquestador · ${profile(s.profile).label || s.profile}`)));
  // Una fila de workers por etapa (el flujo avanza hacia abajo); sin etapas, una sola fila "Workers".
  const groups = [];
  for (const j of jobs) {
    const k = j.stage || 0;
    let g = groups.find(x => x.stage === k);
    if (!g) groups.push(g = { stage: k, jobs: [] });
    g.jobs.push(j);
  }
  groups.sort((a, c) => a.stage - c.stage);
  const cols = Math.max(1, Math.floor((W - GX) / (NW + GX)));
  let y = TOP - 8, srcY = 50;
  for (const g of groups) {
    const names = [...new Set(g.jobs.map(j => j.role).filter(Boolean))].join(', ');
    nodes.push(h('div', { class: 'bgh', style: { top: y + 'px' } }, g.stage ? 'Etapa ' + g.stage : 'Workers', names ? h('span', {}, names) : null));
    const top = y + 20;
    g.jobs.forEach((j, i) => {
      const row = Math.floor(i / cols), inRow = Math.min(cols, g.jobs.length - row * cols), c0 = i % cols;
      const x = Math.max(GX / 2, (W - (inRow * NW + (inRow - 1) * GX)) / 2) + c0 * (NW + GX), yy = top + row * (NH + 14);
      const c = JOB_COLOR[j.status] || 'var(--dim)';
      const dy = (top - srcY) / 2;
      // h() crea elementos HTML; un <path> necesita el espacio de nombres SVG para dibujarse.
      const path = document.createElementNS('http://www.w3.org/2000/svg', 'path');
      path.setAttribute('d', `M ${W / 2} ${srcY} C ${W / 2} ${srcY + dy}, ${x + NW / 2} ${yy - dy}, ${x + NW / 2} ${yy}`);
      path.setAttribute('stroke', c);
      path.setAttribute('opacity', jobSettled(j) ? .55 : 1);
      if (jobActive(j)) path.setAttribute('class', 'run');
      edges.push(path);
      nodes.push(jobNode(s, b, j, x, yy, c));
    });
    const rows = Math.ceil(g.jobs.length / cols);
    y = top + rows * (NH + 14) + 10;
    srcY = y - 14;
  }
  const H = Math.max(TOP + 8, y);
  if (!jobs.length) {
    const step = (n, t, d) => h('div', { class: 'bstep' }, h('b', {}, h('i', {}, String(n)), t), d);
    b.main.replaceChildren(h('div', { class: 'bempty' },
      h('h4', {}, 'Todavía no hay workers'),
      h('div', { class: 'bsteps' },
        step(1, 'Pedile algo', 'Escribile al orquestador en la terminal de arriba, por ejemplo: "revisá el módulo X con el rol Revisor y corregí lo que encuentres con Back".'),
        step(2, 'Reparte', 'Lanza workers: sesiones de claude que trabajan en copias aisladas del proyecto, en paralelo o por etapas.'),
        step(3, 'Los ves acá', 'Cada worker aparece como una tarjeta con lo que hace. Si necesita un permiso dudoso, te lo pregunta en la propia tarjeta.'),
        step(4, 'Aplicás vos', 'Los cambios se juntan aparte. Recién cuando apretás "Aplicar a mi rama" llegan a tu código; nunca hace push.'))));
  } else {
    const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
    svg.setAttribute('width', W); svg.setAttribute('height', H);
    for (const e of edges) svg.append(e);
    b.main.replaceChildren(h('div', { class: 'bcv', style: { width: W + 'px', height: H + 'px' } }, svg, nodes));
  }
  paintDrawer(s, b);
}

function jobNode(s, b, j, x, y, c) {
  const p = profile(j.profile);
  const pend = (j.pending || [])[0];
  const doing = jobActive(j) && j.tool ? `${j.tool} ${j.toolArg || ''}` : '';
  const stateTxt = pend ? 'espera tu permiso' : JOB_TXT[j.status] || j.status;
  const node = h('div', { class: 'jn ' + j.status + (b.sel === j.id ? ' sel' : ''), style: { left: x + 'px', top: y + 'px', width: NW + 'px', height: NH + 'px', '--jc': c },
    title: j.task, onclick: () => { b.sel = b.sel === j.id ? null : j.id; paintBoard(sessionById(s.id)); } },
    h('div', { class: 'jt' }, h('i', { class: 'jd' }), h('span', {}, j.name), j.role ? h('em', {}, (j.stage ? j.stage + '· ' : '') + j.role) : (j.mode !== 'edit' ? h('em', {}, j.mode) : null)),
    h('div', { class: 'js' }, pend ? short(pend.summary, 40) : (doing ? short(doing, 40) : stateTxt)),
    h('div', { class: 'jm' }, [p.label || j.profile, (j.files || []).length ? `${j.files.length} arch.` : '', j.denied ? `${j.denied} denegados` : '', fmtCost(j.cost)].filter(Boolean).join(' · ')));
  if (pend) {
    node.append(h('div', { class: 'ja' },
      h('button', { class: 'ok', onclick: e => { e.stopPropagation(); answerJob(j, pend, true); } }, 'Permitir'),
      h('button', { class: 'no', onclick: e => { e.stopPropagation(); answerJob(j, pend, false); } }, 'Denegar')));
  } else if (jobConflict(j)) {
    node.append(h('div', { class: 'ja' }, h('span', { class: 'jm', style: { color: 'var(--warn)' } }, 'choca con lo integrado')));
  } else if (j.integrated && !j.applied) {
    node.append(h('div', { class: 'ja' }, h('span', { class: 'jm' }, 'integrado en el run')));
  }
  return node;
}

const answerJob = (j, ap, allow, always = false) => api('POST', `/api/jobs/${j.id}/answer`, { approval: ap.id, allow, always }).catch(fail);

async function runApply(r) {
  if (!await confirmBox(`¿Aplicar el run a la rama actual de ${home(r.repo)}?\n\nSe une todo lo que hicieron los workers (${(r.files || []).length} archivos). Rehúsa en main, master y testing, y nunca hace push.`, 'Aplicar a la rama')) return;
  try { await api('POST', `/api/runs/${r.id}/apply`); toast('Run aplicado', 'var(--ok)'); } catch (e) { fail(e); }
}
// El nombre es opcional: sin escribir nada queda el automático (orq/…), que se puede renombrar después con git branch -m.
async function runDeliver(r) {
  const inp = h('input', { placeholder: 'feat/WEB-123-descripcion-corta' });
  const name = await modal('Dejar como rama', [h('div', { style: { whiteSpace: 'pre-line', marginBottom: '8px' } },
    `Los cambios (${(r.files || []).length} archivos) quedan en una rama de ${home(r.repo)}. Tu rama actual no se toca y no se hace push.\n\nNombre de la rama, con el ítem de Jira. Si lo dejás vacío queda ${r.branch}.`), inp], 'Dejar como rama', () => inp.value.trim());
  if (name === null) return;
  try { const res = await api('POST', `/api/runs/${r.id}/deliver`, { name }); toast('Rama lista: ' + res.branch, 'var(--ok)'); } catch (e) { fail(e); }
}
async function runDiscard(r) {
  if (!await confirmBox('¿Descartar el run? Se borran su rama y los worktrees de sus workers; no se puede deshacer.', 'Descartar el run', { danger: true })) return;
  api('POST', `/api/runs/${r.id}/discard`).catch(fail);
}
async function showRunDiff(r) {
  try { viewer('Cambios del run', diffPre(await api('GET', `/api/runs/${r.id}/diff`))); } catch (e) { fail(e); }
}
async function jobDiscard(j) {
  if (!await confirmBox(`¿Descartar los cambios de "${j.name}"? Se borra su worktree y su rama; no se puede deshacer.`, 'Descartar cambios', { danger: true })) return;
  api('POST', `/api/jobs/${j.id}/discard`).catch(fail);
}
async function showJobDiff(j) {
  try { const t = await api('GET', `/api/jobs/${j.id}/diff`); viewer(`Cambios de ${j.name}`, diffPre(t)); } catch (e) { fail(e); }
}
async function clearJobs(s) {
  for (const j of jobsOf(s.id)) if (jobSettled(j) && (!j.worktree || j.applied || j.discarded)) await api('DELETE', `/api/jobs/${j.id}`).catch(() => {});
}

// Detalle de un worker: primero en palabras qué le pasa y qué hizo, después los datos crudos (tarea, eventos).
const STEP_TXT = { Bash: 'Corre', Read: 'Lee', Edit: 'Edita', Write: 'Escribe', MultiEdit: 'Edita', NotebookEdit: 'Edita', Grep: 'Busca en', Glob: 'Busca archivos', LS: 'Lista', TodoWrite: 'Planifica' };
const durTxt = sec => { sec = Math.max(0, Math.round(sec)); return sec < 60 ? sec + ' s' : sec < 3600 ? Math.floor(sec / 60) + ' min ' + (sec % 60) + ' s' : Math.floor(sec / 3600) + ' h ' + Math.floor(sec % 3600 / 60) + ' min'; };

function paintDrawer(s, b) {
  const j = jobsOf(s.id).find(x => x.id === b.sel);
  b.drawer.style.display = j ? '' : 'none';
  if (!j) return;
  const keep = b.drawer.scrollTop;
  b.open = b.open || new Set();
  const pend = (j.pending || [])[0];
  // Las rutas del worktree son larguísimas y no dicen nada: se muestran relativas a su carpeta de trabajo.
  const tidy = t => String(t || '').split(j.dir || '\u0000').join('.').replace(/\/home\/[^/\s]+\//g, '~/');
  const repoName = base(j.repo || j.cwd || '');
  const modeTxt = { edit: 'edita su copia', read: 'solo lee', test: 'solo escribe pruebas' }[j.mode] || j.mode;
  const secs = j.started ? (j.ended || Date.now() / 1000) - j.started : 0;
  const fold = (key, title, body, open = false) => {
    const d = h('details', {}, h('summary', {}, title), body);
    d.open = b.open.has(key) || (open && !b.open.has('-' + key));
    d.addEventListener('toggle', () => { b.open.delete(key); b.open.delete('-' + key); b.open.add(d.open ? key : '-' + key); });
    return d;
  };
  const sec = (title, ...body) => h('div', { class: 'dsec' }, h('div', { class: 'k' }, title), ...body);

  // 1) En palabras: qué le pasa ahora.
  const last = j.tool ? `${STEP_TXT[j.tool] || j.tool} ${short(tidy(j.toolArg), 90)}` : '';
  let now;
  if (pend) now = ['Está frenado esperando tu permiso.', 'Hasta que lo contestes no sigue; si pasan 50 s sin respuesta se deniega solo y vuelve a intentarlo.'];
  else if (j.status === 'queued') now = ['En cola.', 'Se lanza cuando haya lugar: hay un tope de workers a la vez y, si tiene etapa, espera a que terminen las anteriores.'];
  else if (j.status === 'running') now = [`Trabajando hace ${durTxt(secs)}.`, last ? 'Última acción: ' + last : 'Recién arrancó.'];
  else if (j.status === 'done') now = ['Terminó su turno.', jobConflict(j) ? 'Su trabajo choca con lo ya integrado: hay que resolverlo.' : j.integrated && !j.applied ? 'Sus cambios ya están juntos en el run; todavía no llegaron a tu rama.' : j.applied ? 'Sus cambios ya están en tu rama.' : (j.files || []).length ? 'Tiene cambios sin integrar.' : 'No cambió archivos.'];
  else if (j.status === 'cancelled') now = ['Cancelado.', 'Lo que alcanzó a hacer queda en su copia hasta que descartes el run.'];
  else if (j.status === 'timeout') now = ['Se le acabó el tiempo.', 'Lo hecho hasta ahí quedó en su copia; se puede retomar con un mensaje nuevo.'];
  else if (j.status === 'interrupted') now = ['Quedó interrumpido.', 'El servidor se reinició mientras trabajaba.'];
  else now = ['Falló.', j.err ? short(tidy(j.err), 160) : ''];

  const chips = [
    j.role ? 'rol ' + j.role : '', modeTxt, j.stage ? 'etapa ' + j.stage : '', j.profile, j.model, j.turns ? j.turns + ' turnos' : '', fmtCost(j.cost),
    secs ? durTxt(secs) : '', (j.files || []).length ? (j.files.length + (j.files.length === 1 ? ' archivo' : ' archivos')) : '', j.denied ? j.denied + ' denegados' : '',
  ].filter(Boolean);

  const acts = [];
  if (pend) acts.push(h('button', { class: 'primary', onclick: () => answerJob(j, pend, true) }, 'Permitir'), h('button', { class: 'btn', onclick: () => answerJob(j, pend, false) }, 'Denegar'));
  if (j.status === 'queued' || jobActive(j)) acts.push(h('button', { class: 'btn', onclick: async () => { if (await confirmBox(`¿Cancelar «${j.name}»? Lo que ya hizo queda en su copia aislada.`, 'Cancelar tarea', { danger: true })) api('POST', `/api/jobs/${j.id}/cancel`).catch(fail); } }, 'Cancelar'));
  if (j.worktree && j.branch && !j.applied && !j.discarded) acts.push(h('button', { class: 'btn', onclick: () => showJobDiff(j) }, 'Ver cambios'));
  if (jobDiscardable(j)) acts.push(h('button', { class: 'btn', onclick: () => jobDiscard(j) }, 'Descartar'));
  if (jobSettled(j) && (!j.worktree || j.applied || j.discarded)) acts.push(h('button', { class: 'btn', onclick: () => { b.sel = null; api('DELETE', `/api/jobs/${j.id}`).catch(fail); } }, 'Quitar'));

  // 2) Lo que fue haciendo, más nuevo arriba: cada paso en una línea con la ruta recortada.
  const steps = (j.tail || []).slice(-14).reverse().map(t => {
    const m = /^▸ (\S+) ?([\s\S]*)$/.exec(t);
    return m ? h('div', { class: 'stp', title: tidy(t) }, h('b', {}, STEP_TXT[m[1]] || m[1]), h('span', {}, short(tidy(m[2]), 140)))
             : h('div', { class: 'stp say', title: t }, h('b', {}, 'Dice'), h('span', {}, short(t, 200)));
  });
  const evCol = { denied: 'var(--bad)', approval: 'var(--warn)', approved: 'var(--ok)', rejected: 'var(--bad)', error: 'var(--bad)', done: 'var(--ok)', start: 'var(--accent)' };
  const evs = (j.events || []).slice(-14).reverse();

  b.drawer.replaceChildren(
    h('h5', {}, h('i', { class: 'jd', style: { width: '9px', height: '9px', borderRadius: '50%', background: JOB_COLOR[j.status] } }), j.name, h('div', { class: 'grow' }), h('button', { class: 'ib', title: 'Cerrar', onclick: () => { b.sel = null; paintBoard(sessionById(s.id)); } }, '✕')),
    h('div', { class: 'now', style: { borderLeftColor: JOB_COLOR[j.status] } }, h('b', {}, JOB_TXT[j.status][0].toUpperCase() + JOB_TXT[j.status].slice(1) + ' · ' + now[0]), now[1] ? h('div', {}, now[1]) : null,
      j.note ? h('div', { class: 'muted' }, j.note) : null),
    h('div', { class: 'chp' }, chips.map(c => h('span', {}, c))),
    h('div', { class: 'muted' }, `Trabaja en ${repoName || 'el proyecto'}${j.branch ? ' · rama ' + j.branch : ''}`),
    acts.length ? h('div', { class: 'row' }, acts) : null,
    pend ? sec('Pide permiso', h('pre', {}, tidy(pend.summary)), h('div', { class: 'muted' }, 'Si solo lee o corre pruebas dentro de su carpeta, es seguro permitirlo. Dudá de lo que escribe afuera de su carpeta o toca git.')) : null,
    jobConflict(j) ? sec('Conflicto con lo ya integrado', h('pre', {}, j.conflict.join('\n') + '\n\nLos marcadores <<<<<<< quedaron en su worktree. El orquestador le pide al worker que los resuelva (send) y se vuelve a integrar solo.')) : null,
    j.result ? sec('Resultado', h('pre', {}, j.result)) : null,
    j.err && j.status !== 'failed' ? sec('Error', h('pre', {}, tidy(j.err))) : null,
    steps.length ? sec('Qué fue haciendo', h('div', { class: 'stps' }, steps)) : null,
    (j.files || []).length ? fold('files', `Archivos que tocó (${j.files.length})`, h('div', { class: 'fl' }, j.files.map(tidy).join('\n'))) : null,
    fold('task', 'Tarea que recibió', h('pre', {}, j.task)),
    evs.length ? fold('ev', `Registro (${j.eventsN || (j.events || []).length})`, h('div', {}, evs.map(e => h('div', { class: 'ev' }, h('b', { style: { color: evCol[e.kind] || 'var(--mute)' } }, new Date(e.t * 1000).toLocaleTimeString('es-AR') + ' '), short(tidy(e.text), 200))))) : null);
  b.drawer.scrollTop = keep;
}

function renderBoards() { for (const s of S.sessions) if (s.orchestrator) paintBoard(s); }

// Avisos: un worker pide permiso o terminó. Se llama desde refresh() con los jobs nuevos.
function orchNotify(jobs) {
  const prev = S.prevJobs || null, seen = S.prevAsk || new Set();
  S.prevAsk = new Set(); S.prevJobs = {};
  for (const j of jobs) {
    S.prevJobs[j.id] = j.status;
    const orq = sessionById(j.orch);
    for (const ap of j.pending || []) {
      S.prevAsk.add(ap.id);
      if (prev && !seen.has(ap.id)) toast(`❗ ${j.name} pide permiso: ${short(ap.summary, 90)}`, 'var(--warn)', () => orq && select(orq.id));
    }
    if (prev && prev[j.id] && prev[j.id] !== j.status && ['done', 'failed', 'timeout'].includes(j.status) && j.orch !== S.sel)
      toast(`${j.status === 'done' ? '✔ Terminó' : '✖ Falló'} · ${j.name}`, j.status === 'done' ? 'var(--ok)' : 'var(--bad)', () => orq && select(orq.id));
  }
}

// Un rango se elige con barra y el valor al lado, no escribiendo números. Devuelve el input; `.wrap` es el control completo
// (barra + valor) y `.sync()` repinta el valor si se cambia `.value` por código.
function orchRange(v, min, max, step, fmt = x => String(x)) {
  const i = h('input', { type: 'range', min, max, step, value: v, style: { padding: '0' } }), o = h('b', { class: 'rv' });
  i.sync = () => { o.textContent = fmt(+i.value); };
  i.addEventListener('input', i.sync);
  i.wrap = h('div', { class: 'orng' }, i, o);
  i.sync();
  return i;
}

// ------------------------------------------------------------------ nueva sesión: campos del orquestador
// Un solo bloque: una fila por carpeta y, al costado, los roles que entran ahí con un interruptor Edita / Solo lee.
// Qué hace cada rol (modelo, razonamiento, pasos) se define una vez en Ajustes → Orquestación; acá solo se reparte.
// El servidor hace cumplir el reparto al lanzar cada worker (RepoRule.Roles y RepoRule.Access).
// `cwdInput` es el campo "Carpeta" de la sesión: es la carpeta principal y puede cambiar mientras se arma esto.
function orchFields(cwdInput) {
  // Lo que una plantilla trae y acá no se edita (etapas, cuentas extra, modo, presupuesto, ajustes por rol) viaja
  // intacto hasta `get`, para que cargarla y lanzar no pierda nada.
  const st = { rows: [{ main: true, roles: [] }], tune: {}, stages: [], accounts: [], mode: 'edit', budget: 1 };
  const mainPath = () => cwdInput.value.trim().replace(/\/+$/, '');
  const allRoles = () => S.settings.roles || [];
  const roleNames = () => allRoles().map(r => r.name);
  // Un rol arranca con el acceso que tiene definido en Ajustes; "Solo lee" es el único que no edita.
  const defEdit = n => allRoles().find(r => r.name === n)?.mode !== 'read';
  const rng = orchRange, setv = (i, v) => { i.value = v; i.sync(); };
  const par = rng(3, 1, 4, 1), total = rng(4, 1, 6, 1), rounds = rng(2, 1, 3, 1), quota = rng(80, 50, 90, 5, x => x + ' %'),
    mins = rng(15, 1, 30, 1, x => x + ' min'), turns = rng(40, 5, 100, 5);
  const tpl = h('select', { 'aria-label': 'Plantilla' });
  const rowsBox = h('div', { class: 'orows' });

  // Carpetas que se ofrecen al buscar: las recientes y las que cuelgan de la principal o de su carpeta madre (donde suelen
  // vivir los demás repos). Se piden una vez por carpeta principal.
  let sugCache = null;
  const loadSug = async () => {
    const mp = mainPath();
    if (sugCache?.mp === mp) return sugCache.list;
    const out = new Set(), parent = mp.replace(/\/[^/]*$/, '') || '/';
    for (const dir of mp ? [mp, parent] : []) {
      try {
        const d = await api('GET', '/api/dirs?path=' + encodeURIComponent(dir));
        for (const n of d.dirs) out.add(d.path.replace(/\/$/, '') + '/' + n);
        for (const r of d.recent || []) out.add(r);
      } catch { /* carpeta que todavía no existe */ }
    }
    sugCache = { mp, list: [...out] };
    return sugCache.list;
  };

  // Campo de carpeta: se busca escribiendo, se explora con «Examinar» y, si lo escrito no existe, se crea. La carpeta se
  // crea al elegirla (no al lanzar): el servidor descarta las rutas que no existen al normalizar la configuración.
  const picker = row => {
    const val = () => row.main ? mainPath() : row.path || '';
    const inp = h('input', { value: val(), placeholder: 'Buscar o escribir una carpeta', spellcheck: 'false', 'aria-label': row.main ? 'Carpeta principal' : 'Carpeta' });
    const list = h('div', { class: 'fl' });
    list.style.display = 'none';
    const used = p => st.rows.some(r => r !== row && (r.main ? mainPath() : r.path) === p);
    const choose = p => {
      p = p.replace(/\/+$/, '');
      if (!p) return;
      if (used(p)) { toast('Esa carpeta ya está en la lista', 'var(--warn)'); return; }
      if (row.main) { cwdInput.value = p; cwdInput.dispatchEvent(new Event('input')); } else row.path = p;
      paintRows();
    };
    const create = async raw => {
      const full = /^[/~]/.test(raw) ? raw : (mainPath().replace(/\/[^/]*$/, '') || '') + '/' + raw;
      const i = full.lastIndexOf('/');
      try {
        const r = await api('POST', '/api/mkdir', { parent: full.slice(0, i) || '/', name: full.slice(i + 1) });
        sugCache = null; toast('Carpeta creada: ' + home(r.path), 'var(--ok)'); choose(r.path);
      } catch (e) { fail(e); }
    };
    const paintList = async () => {
      const raw = inp.value.trim(), q = raw.toLowerCase(), all = await loadSug();
      const items = all.filter(p => !q || p.toLowerCase().includes(q)).slice(0, 12)
        .map(p => h('button', { type: 'button', class: 'fi', disabled: used(p) || null, onmousedown: e => e.preventDefault(), onclick: () => choose(p) }, home(p), used(p) ? h('small', {}, ' · ya está en la lista') : null));
      if (raw && !all.some(p => p.toLowerCase() === q)) {
        const full = /^[/~]/.test(raw) ? raw : (mainPath().replace(/\/[^/]*$/, '') || '') + '/' + raw;
        // Una ruta escrita a mano que ya existe (más adentro de lo que se sugiere) se usa tal cual; solo si no existe se ofrece crearla.
        let exists = null;
        try { exists = (await api('GET', '/api/dirs?path=' + encodeURIComponent(full))).path; } catch { /* no existe */ }
        if (inp.value.trim() !== raw) return; // se siguió escribiendo mientras se consultaba
        if (exists) items.push(h('button', { type: 'button', class: 'fi new', onmousedown: e => e.preventDefault(), onclick: () => choose(exists) }, 'Usar ', h('b', {}, home(exists))));
        else items.push(h('button', { type: 'button', class: 'fi new', onmousedown: e => e.preventDefault(), onclick: () => create(raw) }, '+ Crear carpeta nueva ', h('b', {}, home(full))));
      }
      if (!items.length) items.push(h('p', { class: 'hint fe' }, 'Escribí el nombre de una carpeta o usá Examinar.'));
      list.replaceChildren(...items);
    };
    const open = () => { list.style.display = ''; paintList(); };
    inp.addEventListener('focus', open);
    inp.addEventListener('input', open);
    inp.addEventListener('blur', () => setTimeout(() => { list.style.display = 'none'; inp.value = val(); }, 150));
    const browse = h('button', { type: 'button', class: 'btn', onclick: async () => {
      const f = folderField(val() || mainPath().replace(/\/[^/]*$/, '') || '/');
      const p = await modal(row.main ? 'Elegir la carpeta principal' : 'Elegir la carpeta de trabajo', [f.input, f.dirs], 'Elegir', () => f.input.value.trim().replace(/\/+$/, '') || null);
      if (p) choose(p);
    } }, 'Examinar');
    if (row.focus) { delete row.focus; setTimeout(() => inp.focus()); }
    return h('div', { class: 'fpk' }, h('div', { class: 'fpr' }, inp, browse), list);
  };

  const paintRows = () => {
    const names = roleNames();
    rowsBox.replaceChildren(...st.rows.map((row, i) => {
      const units = row.roles.map((w, wi) => {
        const free = names.filter(n => n === w.name || !row.roles.some(o => o.name === n));
        const sel = h('select', { 'aria-label': 'Rol', onchange: e => { w.name = e.target.value; w.edit = defEdit(w.name); paintRows(); } },
          ...free.map(n => h('option', { value: n, selected: n === w.name, title: allRoles().find(r => r.name === n)?.description }, n)));
        const txt = h('span', { class: 'swl' }, w.edit ? 'Edita' : 'Solo lee');
        const sw = stSwitch(w.edit, v => { w.edit = v; txt.textContent = v ? 'Edita' : 'Solo lee'; });
        sw.setAttribute('aria-label', `${w.name} puede editar`);
        return h('div', { class: 'un' }, sel, h('span', { class: 'swr' }, sw, txt),
          h('button', { class: 'ib', type: 'button', title: 'Quitar el rol ' + w.name, 'aria-label': 'Quitar el rol ' + w.name, onclick: () => { row.roles.splice(wi, 1); paintRows(); } }, '✕'));
      });
      const left = names.filter(n => !row.roles.some(w => w.name === n));
      const add = h('button', { class: 'btn', type: 'button', disabled: left.length ? null : true, onclick: () => { row.roles.push({ name: left[0], edit: defEdit(left[0]) }); paintRows(); } }, '+ Rol');
      const ready = row.main ? !!mainPath() : !!row.path;
      return h('div', { class: 'orow' },
        h('div', { class: 'fcol' }, h('label', {}, row.main ? 'Carpeta principal' : 'Carpeta'), picker(row),
          row.main ? h('p', { class: 'hint' }, 'Es la carpeta de Nueva sesión: si la cambiás acá, cambia allá. Ahí corre el orquestador.') : null),
        h('div', { class: 'ra' }, h('label', {}, 'Roles y acceso'),
          ready ? h('div', { class: 'ru' }, ...units, add) : h('p', { class: 'hint' }, 'Elegí o creá la carpeta para agregarle roles.')),
        row.main ? h('span') : h('button', { class: 'ib', type: 'button', title: 'Quitar esta carpeta', 'aria-label': 'Quitar esta carpeta', onclick: () => { st.rows.splice(i, 1); paintRows(); } }, '✕'));
    }));
  };
  const addFolder = () => {
    if (st.rows.length >= 10) { toast('Máximo 10 carpetas', 'var(--warn)'); return; }
    st.rows.push({ path: '', roles: [], focus: true }); paintRows();
  };
  // La carpeta principal se cambia también en el selector de Nueva sesión (sin avisar): se mira cada tanto y se deja de
  // mirar cuando la ventana se cierra.
  let last = mainPath();
  const watch = setInterval(() => { if (mainPath() !== last) { last = mainPath(); paintRows(); } }, 400);

  // Plantilla: cargar una o guardar la actual. Las etapas que traiga se avisan, porque acá no se ven.
  const stagesNote = h('p', { class: 'hint' });
  const paintTpl = () => tpl.replaceChildren(h('option', { value: '' }, 'Sin plantilla'), ...(S.settings.flows || []).map(f => h('option', { value: f.name }, f.name)));
  const fill = c => {
    setv(rounds, c.maxRounds || 2); setv(par, c.maxParallel || 3); setv(total, c.maxTotal || 4);
    setv(mins, Math.round((c.timeoutSec || 900) / 60)); setv(quota, c.quotaPct || 80); setv(turns, c.maxTurns || 40);
    st.mode = c.mode || 'edit'; st.budget = c.budgetUsd || 1; st.accounts = c.accounts || []; st.stages = c.stages || []; st.tune = { ...(c.roleTune || {}) };
    stagesNote.textContent = st.stages.length ? 'Esta plantilla también fija el orden de trabajo: ' + st.stages.map(g => g.join(' + ')).join(' → ') + '.' : '';
    const names = roleNames(), mp = mainPath();
    const rules = new Map((c.repos || []).map(r => [r.path, r]));
    const paths = [...new Set([...(c.repos || []).map(r => r.path), ...(c.folders || [])])].filter(p => p !== mp);
    const mk = p => {
      const r = rules.get(p) || {};
      return (r.roles?.length ? r.roles : c.roles || []).filter(n => names.includes(n))
        .map(n => ({ name: n, edit: r.access?.[n] ? r.access[n] === 'edit' : r.readOnly ? false : defEdit(n) }));
    };
    // Una plantilla sin carpetas (lo normal) pone sus roles en la principal.
    st.rows = [{ main: true, roles: rules.has(mp) ? mk(mp) : paths.length ? [] : mk(mp) }, ...paths.map(p => ({ path: p, roles: mk(p) }))];
    paintRows();
  };
  // Aviso de cambios sin guardar: se compara lo que hay en pantalla con lo que tenía al cargar o guardar la plantilla.
  const tplNote = h('span', { class: 'tpln' });
  let snap = null;
  const cur = () => { try { const { accounts: _a, ...rest } = get(); return JSON.stringify(rest); } catch { return null; } };
  const markDirty = () => {
    const dirty = !!tpl.value && snap !== null && cur() !== snap;
    tplNote.textContent = dirty ? `● Hay cambios sin guardar en "${tpl.value}"` : '';
    saveBtn.classList.toggle('primary', dirty);
  };
  tpl.addEventListener('change', () => { const f = (S.settings.flows || []).find(x => x.name === tpl.value); if (f) fill(f.config); snap = f ? cur() : null; markDirty(); });
  const saveFlows = async flows => { try { const r = await api('PUT', '/api/settings', { flows }); S.settings.flows = r.flows; paintTpl(); return true; } catch (e) { fail(e); return false; } };

  // Lanza Error con un mensaje para la persona si algo no cierra (lo muestra el diálogo).
  const get = () => {
    const names = roleNames(), mp = mainPath();
    const rows = st.rows.map(r => ({ path: r.main ? mp : r.path, roles: r.roles.filter(w => names.includes(w.name)) })).filter(r => r.path || r.roles.length);
    if (rows.some(r => !r.path)) throw new Error('Elegí la carpeta de cada fila, o quitala');
    const others = rows.filter(r => r.path !== mp);
    for (const r of others) if (!r.roles.length) throw new Error(`Agregá al menos un rol a ${base(r.path)}, o quitá la carpeta`);
    const mine = rows.find(r => r.path === mp);
    const rule = r => ({ path: r.path, readOnly: false, roles: r.roles.map(w => w.name), access: Object.fromEntries(r.roles.map(w => [w.name, w.edit ? 'edit' : 'read'])) });
    // Si hay roles repartidos y ninguno trabaja en la principal, queda solo de lectura: nadie edita ahí.
    const repos = rows.some(r => r.roles.length) ? [...(mp ? [mine?.roles.length ? rule(mine) : { path: mp, readOnly: true, roles: [] }] : []), ...others.map(rule)] : [];
    return { folders: others.map(r => r.path), repos, roles: [...new Set(rows.flatMap(r => r.roles.map(w => w.name)))], accounts: st.accounts, mode: st.mode,
      stages: st.stages, maxRounds: +rounds.value, maxParallel: +par.value, maxTotal: +total.value, timeoutSec: Math.round(+mins.value * 60), maxTurns: +turns.value,
      quotaPct: +quota.value, budgetUsd: st.budget, coordinator: true, roleTune: st.tune };
  };
  const saveTpl = async () => {
    const name = await ask('Guardar como plantilla', tpl.value, 'Nombre de la plantilla');
    if (!name) return;
    let cfg;
    try { const { accounts: _a, ...rest } = get(); cfg = rest; } catch (e) { toast(e.message, 'var(--bad)'); return; }
    if (await saveFlows([...(S.settings.flows || []).filter(f => f.name !== name), { name, config: cfg }])) { tpl.value = name; snap = cur(); markDirty(); toast('Plantilla guardada', 'var(--ok)'); }
  };
  const delTpl = async () => { if (tpl.value && await confirmBox(`¿Borrar la plantilla "${tpl.value}"?`, 'Borrar plantilla', { danger: true })) { await saveFlows((S.settings.flows || []).filter(f => f.name !== tpl.value)); tpl.value = ''; } };

  const saveBtn = h('button', { class: 'btn', type: 'button', onclick: saveTpl }, 'Guardar como plantilla');
  const lim = (t, c) => h('div', { class: 'lrow' }, h('span', {}, t), c.wrap);
  paintTpl();
  const el = h('div', { class: 'nsr orqcfg' },
    h('div', { class: 'tplrow' }, h('div', { class: 'field tplf' }, h('label', {}, 'Plantilla'), tpl), saveBtn, h('button', { class: 'btn', type: 'button', onclick: delTpl }, 'Borrar')),
    tplNote, stagesNote, rowsBox,
    h('button', { class: 'btn add', type: 'button', onclick: addFolder }, '+ Agregar carpeta'),
    h('div', { class: 'olim2' }, lim('Workers a la vez', par), lim('Máximo de workers', total), lim('Rondas de revisión', rounds),
      lim('Frenar en la ventana de 5 h', quota), lim('Tiempo por worker', mins), lim('Pasos por worker', turns)));
  // Se arranca limpio: sin plantilla, sin roles y sin carpetas extra. Nada viene precargado.
  fill({ maxParallel: 3, maxTotal: 4, maxRounds: 2 }); snap = cur();
  for (const ev of ['input', 'change', 'click']) el.addEventListener(ev, () => setTimeout(markDirty, 0));
  // refresh: al abrir su ventana se repinta con la carpeta de ese momento. dispose: se apaga la vigilancia al cerrar la nueva sesión.
  return { el, get, refresh: () => { last = null; sugCache = null; paintRows(); }, dispose: () => clearInterval(watch) };
}

// ------------------------------------------------------------------ ajustes: reglas y roles
const MODELS_HINT = ['opus', 'sonnet', 'haiku'];
// Editor de roles, reglas y límites. Vive dentro de Ajustes (sección Orquestación), sin ventana aparte:
// una lista a la izquierda y el detalle a la derecha, así 20 roles no son un scroll largo. Se edita una
// copia y nada se guarda hasta "Guardar cambios".
const MODEL_CHOICES = [
  ['', 'La del plan de la cuenta', 'Hereda lo que use la cuenta del worker.'],
  ['opus', 'Opus', 'El más capaz y el más caro. Para diseñar o revisar a fondo.'],
  ['sonnet', 'Sonnet', 'Equilibrado: buen punto de partida para casi todo.'],
  ['haiku', 'Haiku', 'Rápido y barato. Para tareas simples y muchas en paralelo.'],
];
const EFFORT_CHOICES = [['', 'El de la cuenta'], ['low', 'Bajo: rápido'], ['medium', 'Medio'], ['high', 'Alto'], ['xhigh', 'Muy alto'], ['max', 'Máximo: lento y caro']];
const MODE_CHOICES = [['edit', 'Edita', 'Trabaja en su propia copia del proyecto y puede cambiar archivos.'], ['read', 'Solo lee', 'Analiza y responde; no cambia nada.'], ['test', 'Pruebas', 'Solo escribe archivos de prueba.']];

// Catálogo de modelos de la primera cuenta (la de por defecto), para ofrecerlos en los roles. Se pide una vez; mientras
// llega o si falla, el editor usa los alias fijos. Al llegar se repinta el panel que esté abierto.
let roleCat = null, roleCatAsked = false;
function roleCatalog() {
  if (!roleCatAsked) {
    roleCatAsked = true;
    const p = S.profiles.find(x => x.default) || S.profiles[0];
    if (p) api('GET', `/api/profiles/${encodeURIComponent(p.name)}/models`).then(c => { if (c?.models?.length) { roleCat = c; if (typeof S.repaintRoles === 'function') S.repaintRoles(); } }).catch(() => { roleCatAsked = false; });
  }
  return roleCat;
}

function orchPanel() {
  const cur = S.settings;
  const draft = { glob: cur.globalWorkers || 6, blocks: (cur.blocks || []).map(b => ({ ...b })), roles: (cur.roles || []).map(r => ({ ...r, blocks: [...(r.blocks || [])] })) };
  const ui = { tab: 'roles', role: 0, block: 0, dirty: false };
  const host = h('div', { class: 'st-stack' });
  const dirty = () => { ui.dirty = true; foot(); };
  const foot = () => {
    const f = host.querySelector('.st-foot');
    if (f) f.replaceWith(footer());
  };
  const field = (label, hint, control) => h('div', { class: 'ofield' }, h('label', {}, label), control, hint ? h('small', {}, hint) : null);
  const seg = (opts, val, pick) => { const box = h('div', { class: 'seg2' }); const paint = v => box.replaceChildren(...opts.map(([k, l, tip]) => h('button', { type: 'button', title: tip || '', class: k === v ? 'on' : '', onclick: () => { pick(k); paint(k); } }, l))); paint(val); return box; };

  const rolesTab = () => {
    const list = draft.roles, r = list[ui.role];
    const side = h('div', { class: 'olist' },
      ...list.map((x, i) => h('button', { type: 'button', class: 'oitem' + (i === ui.role ? ' on' : ''), onclick: () => { ui.role = i; paint(); } },
        h('b', {}, x.name || '(sin nombre)'), h('span', {}, x.mode))),
      h('button', { type: 'button', class: 'oadd', onclick: () => { list.push({ name: 'nuevo-rol', description: '', mode: 'edit', blocks: ['General'] }); ui.role = list.length - 1; dirty(); paint(); } }, '+ Nuevo rol'));
    if (!r) return h('div', { class: 'osplit' }, side, h('div', { class: 'odetail' }, h('p', { class: 'st-hint' }, 'Todavía no hay roles. Un rol dice qué puede hacer un worker, con qué modelo y bajo qué reglas.')));
    // Los modelos salen de la cuenta (lo mismo que muestra /model); si todavía no llegaron o falló, quedan los tres alias de siempre.
    const cat = roleCatalog();
    const choices = cat ? [['', 'La del plan de la cuenta', 'Hereda lo que use la cuenta del worker.'], ...cat.models.map(m => [m.value, m.label, m.description || ''])] : MODEL_CHOICES;
    const known = choices.some(m => m[0] === (r.model || ''));
    const modelSel = h('select', {}, [...choices.map(m => h('option', { value: m[0], selected: m[0] === (r.model || '') }, m[1])), h('option', { value: '__other', selected: !known }, 'Otro (id exacto)…')]);
    const other = h('input', { value: known ? '' : r.model, placeholder: 'ej. claude-sonnet-5-5', spellcheck: 'false', style: { display: known ? 'none' : '' }, oninput: e => { r.model = e.target.value.trim(); dirty(); } });
    modelSel.addEventListener('change', () => { if (modelSel.value === '__other') { other.style.display = ''; other.focus(); r.model = other.value.trim(); } else { other.style.display = 'none'; r.model = modelSel.value; } dirty(); });
    const tip = choices.find(m => m[0] === (r.model || ''));
    // Esfuerzo: una parada por nivel (la primera hereda el de la cuenta). Tiempo y pasos: 0 hereda el del orquestador.
    const effSteps = EFFORT_CHOICES.map(e => e[0]);
    const effBar = orchRange(Math.max(0, effSteps.indexOf(r.effort || '')), 0, effSteps.length - 1, 1, i => EFFORT_CHOICES[i][1]);
    effBar.addEventListener('input', () => { r.effort = effSteps[+effBar.value]; dirty(); });
    const timeBar = orchRange(Math.round((r.timeoutSec || 0) / 60), 0, 30, 1, x => x ? x + ' min' : 'El del orquestador');
    timeBar.addEventListener('input', () => { r.timeoutSec = +timeBar.value * 60; dirty(); });
    const turnBar = orchRange(r.maxTurns || 0, 0, 100, 5, x => x ? x + ' pasos' : 'El del orquestador');
    turnBar.addEventListener('input', () => { r.maxTurns = +turnBar.value; dirty(); });
    return h('div', { class: 'osplit' }, side, h('div', { class: 'odetail' },
      field('Nombre', 'Es lo que usa el orquestador para elegir el rol.', h('input', { value: r.name, oninput: e => { r.name = e.target.value; dirty(); document.querySelectorAll('.oitem.on b').forEach(b => { b.textContent = r.name || '(sin nombre)'; }); } })),
      field('Cuándo conviene', 'La lee el orquestador para decidir a qué worker darle cada tarea.', h('input', { value: r.description, placeholder: 'ej. Cambios en el backend .NET', oninput: e => { r.description = e.target.value; dirty(); } })),
      field('Qué puede hacer', MODE_CHOICES.find(m => m[0] === r.mode)?.[2], seg(MODE_CHOICES, r.mode, v => { r.mode = v; dirty(); paint(); })),
      field('Modelo', tip ? tip[2] : 'Un id exacto de modelo.', h('div', { class: 'st-stack', style: { gap: '6px' } }, modelSel, other)),
      field('Esfuerzo de razonamiento', 'Más esfuerzo piensa más y gasta más cuota.', effBar.wrap),
      field('Tiempo máximo', 'Cuánto puede tardar un worker de este rol antes de cortarse.', timeBar.wrap),
      field('Pasos máximos', 'Un paso es una vuelta del worker con el modelo: leer, editar o correr algo.', turnBar.wrap),
      field('Reglas que lleva', 'Se suman al prompt del worker. Se editan en la pestaña Reglas.', h('div', { class: 'chips' }, draft.blocks.map(b => h('button', { type: 'button', class: 'chip' + (r.blocks.includes(b.name) ? ' on' : ''), onclick: () => { r.blocks = r.blocks.includes(b.name) ? r.blocks.filter(x => x !== b.name) : [...r.blocks, b.name]; dirty(); paint(); } }, b.name)))),
      h('div', {}, h('button', { class: 'btn danger', onclick: async () => { if (!await confirmBox(`¿Quitar el rol "${r.name}"?`, 'Quitar rol', { danger: true })) return; list.splice(ui.role, 1); ui.role = Math.max(0, ui.role - 1); dirty(); paint(); } }, 'Quitar este rol'))));
  };

  const blocksTab = () => {
    const list = draft.blocks, b = list[ui.block];
    const side = h('div', { class: 'olist' },
      ...list.map((x, i) => h('button', { type: 'button', class: 'oitem' + (i === ui.block ? ' on' : ''), onclick: () => { ui.block = i; paint(); } }, h('b', {}, x.name || '(sin nombre)'), h('span', {}, `${draft.roles.filter(r => r.blocks.includes(x.name)).length} roles`))),
      h('button', { type: 'button', class: 'oadd', onclick: () => { list.push({ name: 'Nuevo bloque', text: '' }); ui.block = list.length - 1; dirty(); paint(); } }, '+ Nueva regla'));
    if (!b) return h('div', { class: 'osplit' }, side, h('div', { class: 'odetail' }));
    const general = b.name === 'General';
    return h('div', { class: 'osplit' }, side, h('div', { class: 'odetail' },
      h('p', { class: 'st-hint' }, 'Textos cortos y de un solo tema que se agregan al prompt de los workers. "General" lo llevan todos. Lo que se hace cumplir de verdad son los permisos del rol, no estos textos.'),
      field('Nombre', general ? 'Obligatorio: no se puede renombrar ni quitar.' : null, h('input', { value: b.name, disabled: general ? true : null, oninput: e => { const old = b.name; b.name = e.target.value; draft.roles.forEach(r => { r.blocks = r.blocks.map(x => x === old ? b.name : x); }); dirty(); document.querySelectorAll('.oitem.on b').forEach(n => { n.textContent = b.name || '(sin nombre)'; }); } })),
      field('Texto', null, h('textarea', { spellcheck: 'false', rows: 10, oninput: e => { b.text = e.target.value; dirty(); } }, b.text)),
      general ? null : h('div', {}, h('button', { class: 'btn danger', onclick: async () => { if (!await confirmBox(`¿Quitar la regla "${b.name}"? También se saca de los roles que la usan.`, 'Quitar regla', { danger: true })) return; list.splice(ui.block, 1); draft.roles.forEach(r => { r.blocks = r.blocks.filter(x => x !== b.name); }); ui.block = Math.max(0, ui.block - 1); dirty(); paint(); } }, 'Quitar esta regla'))));
  };

  const limitsTab = () => h('div', { class: 'st-stack' },
    stGroup('Límites', stRow('Máximo de workers vivos', 'Entre todos los orquestadores juntos, para que varios a la vez no agoten la cuota.',
      h('input', { type: 'number', min: 1, max: 20, value: draft.glob, style: { width: '84px' }, oninput: e => { draft.glob = +e.target.value; dirty(); } }))),
    stGroup('Valores de fábrica', stRow('Restaurar roles y reglas', 'Vuelve a los que trae la app. Las plantillas no se tocan. Quedan sin guardar hasta que apretes Guardar.',
      h('button', { class: 'btn', onclick: async () => {
        if (!await confirmBox('¿Restaurar las reglas y los roles de fábrica? Se pierden los cambios sin guardar de esta pantalla.', 'Restaurar', { danger: true })) return;
        try { const d = await api('GET', '/api/library/defaults'); draft.blocks = d.blocks; draft.roles = d.roles; ui.role = ui.block = 0; dirty(); toast('Restaurados; falta guardar'); } catch (e) { fail(e); }
      } }, 'Restaurar')),
      // Suma los roles y reglas de fábrica que falten, sin tocar los que ya hay: sirve para tener a mano los generales
      // (Planner, Back, Front, Tester, Docs, Revisor) al lado de los propios de un proyecto.
      stRow('Agregar roles generales', 'Suma los de fábrica que falten (por nombre) y deja los tuyos como están. Quedan sin guardar hasta que apretes Guardar.',
        h('button', { class: 'btn', onclick: async () => {
          try {
            const d = await api('GET', '/api/library/defaults');
            const hasR = new Set(draft.roles.map(r => r.name)), hasB = new Set(draft.blocks.map(b => b.name));
            const nr = d.roles.filter(r => !hasR.has(r.name)), nb = d.blocks.filter(b => !hasB.has(b.name));
            if (!nr.length && !nb.length) { toast('Ya están todos'); return; }
            draft.roles.push(...nr); draft.blocks.push(...nb); ui.role = ui.block = 0; dirty(); toast(`Agregados ${nr.length} roles; falta guardar`);
          } catch (e) { fail(e); }
        } }, 'Agregar'))));

  const footer = () => h('div', { class: 'st-foot' + (ui.dirty ? ' dirty' : '') },
    h('span', {}, ui.dirty ? 'Hay cambios sin guardar' : 'Todo guardado'),
    h('span', { class: 'grow' }),
    ui.dirty ? h('button', { class: 'btn', onclick: () => { settingsDialog('orch'); } }, 'Descartar') : null,
    h('button', { class: 'primary', disabled: ui.dirty ? null : true, onclick: async () => {
      try {
        const res = await api('PUT', '/api/settings', { globalWorkers: +draft.glob, blocks: draft.blocks, roles: draft.roles });
        Object.assign(S.settings, { globalWorkers: res.globalWorkers, blocks: res.blocks, roles: res.roles });
        draft.blocks = res.blocks.map(b => ({ ...b })); draft.roles = res.roles.map(r => ({ ...r, blocks: [...(r.blocks || [])] }));
        ui.dirty = false; toast('Reglas y roles guardados', 'var(--ok)'); paint();
      } catch (e) { fail(e); }
    } }, 'Guardar cambios'));

  const paint = () => {
    const tabs = h('div', { class: 'seg2' }, [['roles', `Roles (${draft.roles.length})`], ['blocks', `Reglas (${draft.blocks.length})`], ['limits', 'Límites']].map(([k, l]) => h('button', { type: 'button', class: ui.tab === k ? 'on' : '', onclick: () => { ui.tab = k; paint(); } }, l)));
    host.replaceChildren(tabs, ui.tab === 'roles' ? rolesTab() : ui.tab === 'blocks' ? blocksTab() : limitsTab(), footer());
  };
  S.repaintRoles = () => { if (host.isConnected) paint(); };
  paint();
  return host;
}
