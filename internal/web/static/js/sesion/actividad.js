'use strict';
// ---- Indicador de actividad (barra de arriba) ----
// Dice si la sesión elegida se mueve de verdad. «Trabajando» corre mientras la terminal o claude hayan hecho algo en los
// últimos 30 s; pasado eso queda quieto y en ámbar con el tiempo, porque un estado «trabajando» que no se mueve es lo que
// hay que notar. El servidor manda cuánto hace que no se mueve (idleMs) y acá se le suma lo que pasó desde que llegó.
const IDLE_STALL_MS = 30000;
function idleNow(s) { return (s.idleMs ?? 0) + (Date.now() - (S.recvAt || Date.now())); }
// Una rama por agente hasta dos; con tres o más sigue habiendo dos y la de abajo se engrosa (solo dice «hay gente trabajando»).
function ramaSvg(agents, stalled) {
  const ramas = agents >= 2 ? 2 : 1, grueso = agents >= 3, W = 64, H = 26, x0 = 6, xs = 22, x1 = 58, cy = H / 2;
  const ys = ramas === 1 ? [cy] : [5, H - 5];
  const el = h('span', { class: 'br' + (stalled ? ' q' : ''), style: { width: W + 'px' } });
  let svg = `<svg viewBox="0 0 ${W} ${H}" width="${W}" height="${H}" aria-hidden="true">`, dots = '';
  ys.forEach((y, i) => {
    const d = ramas === 1 ? `M${x0} ${cy} H${x1}` : `M${x0} ${cy} H${xs} C${xs + 12} ${cy} ${xs + 12} ${y} ${x1} ${y}`;
    svg += `<path class="ln${grueso && i === 1 ? ' th' : ''}" d="${d}"/><circle class="nd hit" style="--d:${i * 0.4}s" cx="${x1}" cy="${y}" r="3.2"/>`;
    dots += `<i class="p" style="offset-path:path('${d}');animation-delay:${i * 0.4}s"></i>`;
  });
  el.innerHTML = svg + `<circle class="o" cx="${x0}" cy="${cy}" r="3.6"/></svg>` + dots;
  return el;
}
let actKey = '';
function renderActivity() {
  const el = document.getElementById('actInd'); if (!el) return;
  const s = sessionById(S.sel);
  if (!s || s.kind === 'shell') { el.style.display = 'none'; actKey = ''; return; }
  // Siempre visible: verde y en movimiento mientras trabaja; naranja y quieto si no hace nada o se trabó (sin contador).
  // Con subagentes o un comando en segundo plano la sesión trabaja aunque su terminal esté quieta (espera lo que le devuelvan o
  // que termine): no se la marca trabada por no escribir. Antes, sin el estado «trabajando» el indicador los ignoraba y quedaba ámbar.
  const n = (s.agents || []).length, bg = (s.background || []).length, idle = idleNow(s);
  const working = s.state === 'working' || n > 0 || bg > 0;
  const stalled = !working || (idle > IDLE_STALL_MS && !n && !bg);
  const key = `${s.id}|${stalled}|${Math.min(n, 3)}`;
  el.style.display = 'inline-flex';
  el.classList.toggle('q', stalled);
  el.title = !working ? 'Sin actividad' : bg && !n && s.state !== 'working' ? `Corriendo en segundo plano: ${s.background[0].desc || 'comando'}` : stalled ? `Sin actividad hace ${Math.round(idle / 1000)} s: figura en marcha pero la terminal no escribe` : (n ? `Trabajando · ${n} ${n === 1 ? 'agente' : 'agentes'}` : 'Trabajando');
  if (key !== actKey) { actKey = key; el.replaceChildren(ramaSvg(n, stalled)); }
}
setInterval(renderActivity, 3000);
// Insignia con la cantidad de subagentes que esa sesión tiene corriendo (nada si no hay ninguno).
const ROBOT = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="5" y="8" width="14" height="11" rx="3"/><path d="M12 5v3M9 13h.01M15 13h.01M9.5 16h5"/><circle cx="12" cy="4" r="1"/></svg>';
function robotIcon() { const d = document.createElement('span'); d.innerHTML = ROBOT; const s = d.firstChild; s.setAttribute('width', '14'); s.setAttribute('height', '14'); return s; }
function agentChip(s) {
  const n = (s.agents || []).length;
  if (!n) return null;
  return h('span', { class: 'agchip', title: n + (n === 1 ? ' agente en marcha' : ' agentes en marcha') }, robotIcon(), String(n));
}
// Total de la barra de arriba: todos los subagentes de todas las sesiones y en cuántas sesiones están.
function renderAgentTotal() {
  renderAgentsBox();
  const el = document.getElementById('agTotal'); if (!el) return;
  const con = (S.sessions || []).filter(s => (s.agents || []).length);
  const n = con.reduce((a, s) => a + s.agents.length, 0);
  el.style.display = n ? 'inline-flex' : 'none';
  el.replaceChildren(robotIcon(), `${n} ${n === 1 ? 'agente' : 'agentes'} en paralelo` + (con.length > 1 ? ` · en ${con.length} sesiones` : ''));
}
// Lista de la barra izquierda: cada subagente en marcha, de cualquier sesión, con el nombre de la sesión que lo corre. Un clic
// lleva a esa sesión (el panel no sabe qué tarea hace cada uno: los hooks de claude avisan el tipo y el inicio, nada más).
let agentsKey = '';
function renderAgentsBox() {
  const box = document.getElementById('agentsbox'); if (!box) return;
  const rows = [];
  for (const s of S.sessions || []) for (const a of s.agents || []) rows.push({ s, a });
  rows.sort((x, y) => x.a.since - y.a.since);
  box.style.display = rows.length ? '' : 'none';
  // Si no cambió quién corre qué, solo se refrescan los tiempos: así un clic no se pierde porque la lista se rearmó en medio.
  const key = rows.map(r => r.s.id + r.a.id).join(',') + '|' + S.sel;
  if (key === agentsKey) { box.querySelectorAll('.tm').forEach((el, i) => { if (rows[i]) el.textContent = agentAge(rows[i].a.since); }); return; }
  agentsKey = key;
  if (!rows.length) { box.replaceChildren(); return; }
  box.replaceChildren(h('div', { class: 'ah' }, `Agentes · ${rows.length}`), ...rows.map(({ s, a }) => {
    const w = wsById(s.workspace);
    return h('div', { class: 'arow' + (S.sel === s.id ? ' on' : ''), title: `${a.type || 'agente'} en la sesión «${s.name}»`, onclick: () => select(s.id) },
      robotIcon(), h('span', { class: 'ty' }, a.type || 'agente'),
      h('span', { class: 'ss', style: { '--c': w?.color } }, h('i'), s.name), h('span', { class: 'tm' }, agentAge(a.since)));
  }));
}
setInterval(renderAgentsBox, 1000);
function agentAge(since) { const sg = Math.max(0, Math.round((Date.now() - since) / 1000)); return Math.floor(sg / 60) + ':' + String(sg % 60).padStart(2, '0'); }
// Lista de la pestaña Info: una fila por subagente con su tipo y cuánto lleva.
function agentList(s) {
  const a = s.agents || [];
  if (!a.length) return h('div', { class: 'mute' }, 'Ninguno en marcha');
  return h('div', { class: 'aglist' }, ...a.map(x => h('div', { class: 'agrow' }, robotIcon(), h('span', { class: 'ty' }, x.type || 'agente'), h('span', { class: 'tm' }, agentAge(x.since)))));
}
