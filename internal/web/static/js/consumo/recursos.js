// Consumo por sesión: un botón en la barra de arriba con la RAM total de las sesiones y, al abrirlo, una fila por sesión
// con su RAM, su CPU y cuántos procesos (y MCP) tiene. El servidor mide bajo demanda (recursos.go), así que esto solo
// pregunta mientras la ventana está a la vista: cada 20 s con el panel cerrado y cada 5 s con el panel abierto.
// Usa del script principal: h, S, api, sessionColor, sessionById, icon.

const resCss = document.createElement('style');
resCss.textContent = `
.resb{display:inline-flex;align-items:center;gap:8px;min-height:36px;padding:0 12px;border:1px solid var(--line);background:var(--panel);color:var(--fg);border-radius:8px;font:600 13px var(--sans);cursor:pointer}
.resb[hidden]{display:none}
.resb:hover{background:var(--hover)}
.resb.warn{border-color:var(--warn);color:var(--warn)}
.resb.open{border-color:var(--accent)}
.resb svg{width:16px;height:16px;fill:none;stroke:currentColor;stroke-width:2;stroke-linecap:round;stroke-linejoin:round}
.respop{position:fixed;z-index:60;width:min(620px,96vw);background:var(--menu-bg);border:1px solid var(--menu-line);border-radius:12px;box-shadow:0 20px 60px rgba(0,0,0,.6);overflow:hidden;font:13px var(--sans);color:var(--fg)}
.respop .rh{padding:16px 20px 12px;display:flex;align-items:baseline;gap:12px;border-bottom:1px solid var(--line)}
.respop .rh b{font-size:15px}.respop .rh span{font-size:12px;color:var(--mute)}
.respop .rs{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:12px;padding:14px 20px;border-bottom:1px solid var(--line)}
.respop .rs div{display:flex;flex-direction:column;gap:2px}.respop .rs small{font-size:12px;color:var(--mute)}.respop .rs strong{font-size:17px}
.respop .rr{display:grid;grid-template-columns:minmax(0,1.5fr) minmax(0,1.6fr) 56px;align-items:center;gap:16px;min-height:56px;padding:6px 20px;border-bottom:1px solid var(--line)}
.respop .rr .nm{display:flex;align-items:center;gap:10px;min-width:0}
.respop .rr .nm i{width:10px;height:10px;border-radius:5px;flex:none}
.respop .rr .nm div{display:flex;flex-direction:column;min-width:0}
.respop .rr .nm b{font-size:14px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.respop .rr .nm small{font-size:12px;color:var(--mute)}
.respop .rr .mem{display:flex;flex-direction:column;gap:5px}.respop .rr .mem span{font-weight:700}
.respop .rr .trk{height:6px;border-radius:3px;background:var(--panel2);overflow:hidden}
.respop .rr .trk i{display:block;height:100%;border-radius:3px;background:var(--accent)}
.respop .rr.hi .trk i{background:var(--warn)}
.respop .rr .cpu{text-align:right;font:12px var(--mono)}
.respop .rr .alta{font-size:11px;font-weight:700;padding:1px 7px;margin-left:8px;border-radius:10px;border:1px solid var(--warn);color:var(--warn)}
.respop .rf{padding:12px 20px;font-size:12px;line-height:1.6;color:var(--mute);background:var(--panel)}
.respop .rf b{color:var(--fg)}
.respop .re{padding:20px;color:var(--mute)}
`;
document.head.append(resCss);

const RES_WARN_MB = 2560; // una sesión que pasa de acá se marca como «alta»
const RES_CHIP = '<svg viewBox="0 0 24 24" aria-hidden="true"><rect x="4" y="4" width="16" height="16" rx="2"/><path d="M9 9h6v6H9zM9 1v3M15 1v3M9 20v3M15 20v3M1 9h3M1 15h3M20 9h3M20 15h3"/></svg>';
const res = { data: null, pop: null, timer: 0, btn: null };

const resMem = mb => mb >= 1024 ? (mb / 1024).toLocaleString('es-AR', { maximumFractionDigits: 1 }) + ' GB' : mb + ' MB';

async function resLoad() {
  if (document.hidden) return;
  try { res.data = await api('GET', '/api/resources'); } catch { return; }
  if (!res.data.supported) { res.btn.hidden = true; return; }
  resPaint();
}

function resPaint() {
  const d = res.data;
  if (!d || !res.btn) return;
  const hi = d.sessions.some(s => s.mb >= RES_WARN_MB);
  res.btn.hidden = false;
  res.btn.className = 'resb' + (hi ? ' warn' : '') + (res.pop ? ' open' : '');
  res.btn.innerHTML = RES_CHIP + `<b>${resMem(d.totalMb)}</b>`;
  res.btn.setAttribute('aria-label', `Consumo por sesión: ${resMem(d.totalMb)} en total`);
  if (res.pop) resPopFill();
}

function resPopFill() {
  const d = res.data, max = Math.max(1, ...d.sessions.map(s => s.mb));
  const row = s => {
    const sess = sessionById(s.id), hi = s.mb >= RES_WARN_MB;
    return h('div', { class: 'rr' + (hi ? ' hi' : '') },
      h('div', { class: 'nm' }, h('i', { style: { background: sess ? sessionColor(sess) : 'var(--accent)' } }),
        h('div', {}, h('b', {}, s.name, hi ? h('span', { class: 'alta' }, 'alta') : null),
          h('small', {}, `${s.procs} ${s.procs === 1 ? 'proceso' : 'procesos'} · ${s.mcp} MCP`))),
      h('div', { class: 'mem' }, h('span', {}, resMem(s.mb)), h('div', { class: 'trk' }, h('i', { style: { width: Math.max(2, Math.round(100 * s.mb / max)) + '%' } }))),
      h('div', { class: 'cpu' }, Math.round(s.cpu) + ' %'));
  };
  res.pop.replaceChildren(
    h('div', { class: 'rh' }, h('b', {}, 'Recursos por sesión'), h('span', {}, 'RAM y CPU · se actualiza cada 5 s')),
    h('div', { class: 'rs' },
      h('div', {}, h('small', {}, 'Sesiones'), h('strong', {}, resMem(d.totalMb))),
      h('div', {}, h('small', {}, 'Manager (servidor)'), h('strong', {}, resMem(d.managerMb))),
      h('div', {}, h('small', {}, 'PC libre'), h('strong', {}, resMem(d.freeMb)))),
    ...(d.sessions.length ? d.sessions.map(row) : [h('div', { class: 're' }, 'No hay sesiones abiertas.')]),
    h('div', { class: 'rf' }, h('b', {}, 'Whisper en la PC: '), d.whisper.loaded ? `cargado (${resMem(d.whisper.mb)})` : 'apagado',
      '. Los MCP se cuentan por el nombre del comando: es aproximado. La memoria del navegador no entra acá.'));
}

function resClose() {
  if (!res.pop) return;
  res.pop.remove(); res.pop = null;
  document.removeEventListener('mousedown', resOutside, true);
  document.removeEventListener('keydown', resKey, true);
  res.btn.setAttribute('aria-expanded', 'false');
  resSchedule(20000); resPaint();
}
const resOutside = e => { if (res.pop && !res.pop.contains(e.target) && !res.btn.contains(e.target)) resClose(); };
const resKey = e => { if (e.key === 'Escape') { e.stopPropagation(); resClose(); } };

async function resOpen() {
  res.pop = h('div', { class: 'respop', role: 'dialog', 'aria-label': 'Consumo por sesión' });
  document.body.append(res.pop);
  const r = res.btn.getBoundingClientRect();
  res.pop.style.top = r.bottom + 8 + 'px';
  res.pop.style.left = Math.max(8, Math.min(r.right - 620, innerWidth - 628)) + 'px';
  document.addEventListener('mousedown', resOutside, true);
  document.addEventListener('keydown', resKey, true);
  res.btn.setAttribute('aria-expanded', 'true');
  if (res.data) resPopFill();
  resSchedule(5000);
  await resLoad();
}

function resSchedule(ms) { clearInterval(res.timer); res.timer = setInterval(resLoad, ms); }

// Se arma al terminar de cargar la página: este archivo se carga ANTES que el script principal, que es el que define `h`.
function resInit() {
  const ancla = document.getElementById('actInd');
  if (!ancla) return;
  res.btn = h('button', { class: 'resb', 'aria-haspopup': 'dialog', 'aria-expanded': 'false', title: 'Consumo de RAM y CPU por sesión',
    onclick: () => (res.pop ? resClose() : resOpen()) });
  res.btn.hidden = true; // aparece cuando llega la primera medición (y solo si el servidor la puede hacer)
  ancla.before(res.btn);
  resLoad();
  resSchedule(20000);
  document.addEventListener('visibilitychange', () => { if (!document.hidden) resLoad(); });
}
document.addEventListener('DOMContentLoaded', resInit);
