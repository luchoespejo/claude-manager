// Panel de sprint de Jira (tercera vista del tablero, al lado de «Mi foco» y «Tablero»): una foto de cómo va el sprint
// activo, cómo viene el ritmo y cómo se reparte. Los números los calcula el servidor (jira_sprint.go) para que la PC y el
// celular muestren lo mismo. Usa lo de jira.js y del script principal (h, api, fail, pref, jiraAccts).

const jiraSprintCss = document.createElement('style');
jiraSprintCss.textContent = `
.sp{flex:1;min-height:0;overflow-y:auto;padding:20px 32px 32px;display:flex;flex-direction:column;gap:20px}
.sp-head{display:flex;align-items:center;gap:16px;flex-wrap:wrap}
.sp-head h3{margin:0;font:700 20px var(--sans)}
.sp-tag{font:600 12px var(--sans);padding:3px 10px;border-radius:12px;border:1px solid var(--line);white-space:nowrap}
.sp-tag.ok{color:var(--ok);border-color:var(--ok)}.sp-tag.warn{color:var(--warn);border-color:var(--warn)}
.sp-sub{font:13px var(--sans);color:var(--mute)}
.sp-cols{display:flex;gap:20px;align-items:flex-start}
.sp-main{flex:1;min-width:0;display:flex;flex-direction:column;gap:20px}
.sp-side{width:300px;flex:none;display:flex;flex-direction:column;gap:20px}
.sp-card{background:var(--panel);border:1px solid var(--line);border-radius:12px;padding:20px 24px}
.sp-card.warn{border-color:var(--warn)}
.sp-card h4{margin:0 0 14px;font:700 12px var(--sans);letter-spacing:.6px;text-transform:uppercase;color:var(--mute)}
.sp-big{font:700 40px/1 var(--sans)}.sp-big small{font:400 15px var(--sans);color:var(--mute)}
.sp-note{font:13px/1.45 var(--sans);color:var(--mute);margin-top:8px}
.sp-kpis{display:grid;grid-template-columns:repeat(4,minmax(0,1fr));gap:20px}
.sp-row{display:flex;justify-content:space-between;font:14px var(--sans);margin-bottom:8px}.sp-row b{font-weight:700}
.sp-track{height:14px;border-radius:7px;background:var(--panel2);overflow:hidden}.sp-track i{display:block;height:100%;border-radius:7px}
.sp-msg{display:flex;gap:10px;align-items:center;font:14px/1.45 var(--sans);margin-top:16px}
.sp-stack{display:flex;gap:2px;height:48px}
.sp-stack i{display:flex;align-items:center;padding:0 14px;font:700 14px var(--sans);color:#0b0e14;font-style:normal;border-radius:4px;min-width:0;white-space:nowrap;overflow:hidden}
.sp-stack i:first-child{border-radius:8px 4px 4px 8px}.sp-stack i:last-child{border-radius:4px 8px 8px 4px}.sp-stack i:only-child{border-radius:8px}
.sp-leg{display:flex;gap:22px;flex-wrap:wrap;font:12px var(--sans);color:var(--mute);margin:12px 0 0}
.sp-leg span{display:flex;align-items:center;gap:7px}.sp-leg b{width:12px;height:12px;border-radius:3px;display:inline-block}
.sp-watch{display:flex;gap:14px;align-items:center;min-height:48px;border-top:1px solid var(--line);cursor:pointer}
.sp-watch:hover{background:var(--hover)}
.sp-watch .k{font:700 12px var(--mono);width:62px;flex:none;color:var(--accent)}
.sp-watch .t{flex:1;min-width:0;font:14px var(--sans);white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.sp-watch .r{flex:none;font:12px var(--sans);padding:3px 10px;border:1px solid var(--line);border-radius:12px}
.sp-grp{display:flex;align-items:center;gap:14px;min-height:52px;border-top:1px solid var(--line)}
.sp-grp .n{width:110px;flex:none;font:14px var(--sans);white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.sp-grp .a{flex:1;min-width:0}.sp-grp .t{width:74px;flex:none;text-align:right;font:13px var(--sans);color:var(--mute)}
.sp-bar{display:flex;gap:2px;height:28px}
.sp-bar i{display:flex;align-items:center;justify-content:center;font:700 12px var(--sans);color:#0b0e14;font-style:normal;border-radius:4px;min-width:0}
.sp-two{display:flex;gap:20px}.sp-two>*{flex:1;min-width:0}
.sp-chart svg{width:100%;height:auto;display:block}
.sp-tl{position:relative;height:22px;display:flex;gap:3px;margin-top:38px}
.sp-tl i{flex:1;background:var(--panel2);border:1px solid var(--line);border-radius:3px}.sp-tl i.p{background:#aab3c9;border-color:#aab3c9}
.sp-tl .now{position:absolute;top:-8px;width:2px;height:38px;background:var(--fg)}
.sp-tl .nl{position:absolute;top:-30px;transform:translateX(-50%);font:700 12px var(--sans);white-space:nowrap}
.sp-empty{padding:60px 20px;text-align:center;color:var(--mute);font:14px/1.6 var(--sans)}
@media(max-width:1100px){.sp-cols,.sp-two{flex-direction:column}.sp-side{width:auto;flex-direction:row;flex-wrap:wrap}.sp-side>*{flex:1 1 220px}.sp-kpis{grid-template-columns:repeat(2,minmax(0,1fr))}}
`;
document.head.append(jiraSprintCss);

const jiraSprintData = {}; // cuenta -> { subs, views, error, loading, at }
const SP_DAY = 86400000;
const SP_COL = { done: 'var(--ok)', doing: 'var(--accent)', todo: 'var(--mute)', wait: '#4a5068' };
const spDate = ms => new Date(ms).toLocaleDateString('es-AR', { day: 'numeric', month: 'short' }).replace('.', '');
const spPlural = (n, a, b) => n === 1 ? a : b;

async function jiraSprintLoad(a, redraw, refresh) {
  const subs = pref.get(`jsubs:${a.id}`, true);
  const d = jiraSprintData[a.id] || (jiraSprintData[a.id] = {});
  // Un «Actualizar» que llega con una lectura en curso no se descarta: esa lectura pudo salir sin refresh (la dispara el propio
  // redibujo del botón, antes de este pedido) y traería lo que el servidor tenía en su caché. Se repite al terminar, ya forzada.
  if (d.loading) { if (refresh) d.again = true; return; }
  if (!refresh && d.views && d.subs === subs && Date.now() - d.at < 60000) return;
  if (!refresh && d.error && Date.now() - (d.errAt || 0) < 30000) return; // sin esto, un error se reintenta en cada redibujo
  d.loading = true; d.error = '';
  try {
    d.views = await api('GET', `/api/jira/accounts/${a.id}/sprints?subtasks=${subs ? 1 : 0}${refresh ? '&refresh=1' : ''}`);
    d.subs = subs; d.at = Date.now();
  } catch (e) { d.error = e.message || String(e); d.errAt = Date.now(); }
  d.loading = false;
  if (d.again) { d.again = false; return jiraSprintLoad(a, redraw, true); }
  redraw();
}

// Los controles propios de esta vista, para la barra de arriba: las tres miradas, subtareas y el sprint si hay varios.
function jiraSprintControls(a, redraw) {
  const d = jiraSprintData[a.id] || {};
  const sub = pref.get(`jsprint:${a.id}`, 'pan');
  const seg = h('div', { class: 'jseg', title: 'Tres miradas del mismo sprint' }, ...[['pan', 'Panorama'], ['rit', 'Ritmo'], ['eq', 'Equipo']].map(([k, t]) =>
    h('button', { class: sub === k ? 'on' : '', onclick: () => { pref.set(`jsprint:${a.id}`, k); redraw(); } }, t)));
  const subs = pref.get(`jsubs:${a.id}`, true);
  const out = [seg,
    h('button', { class: 'btn', title: 'Jira cuenta las subtareas como actividades; así coinciden los números', onclick: () => { pref.set(`jsubs:${a.id}`, !subs); jiraSprintLoad(a, redraw, true); redraw(); } }, subs ? 'Con subtareas' : 'Sin subtareas')];
  if ((d.views || []).length > 1) {
    const cur = pref.get(`jsp:${a.id}`, 0);
    out.push(h('select', { onchange: e => { pref.set(`jsp:${a.id}`, +e.target.value); redraw(); } },
      d.views.map((v, i) => h('option', { value: i, selected: i === (cur < d.views.length ? cur : 0) }, v.sprint.name))));
  }
  return out;
}

function jiraSprintBody(a, redraw) {
  const d = jiraSprintData[a.id];
  jiraSprintLoad(a, redraw, false);
  const wrap = h('div', { class: 'sp' });
  if (!d || (d.loading && !d.views)) { wrap.append(h('div', { class: 'sp-empty' }, 'Leyendo el sprint…')); return wrap; }
  if (d.error && !d.views) { wrap.append(h('div', { class: 'sp-empty' }, '⚠ ' + d.error)); return wrap; }
  if (!d.views.length) {
    wrap.append(h('div', { class: 'sp-empty' }, 'No hay un sprint activo en esta cuenta.', h('br'), 'Cuando se inicie uno en Jira, aparece acá.'));
    return wrap;
  }
  const cur = pref.get(`jsp:${a.id}`, 0);
  const v = d.views[cur < d.views.length ? cur : 0];
  const sub = pref.get(`jsprint:${a.id}`, 'pan');
  wrap.append(spHead(v), sub === 'rit' ? spRitmo(v) : sub === 'eq' ? spEquipo(v) : spPanorama(a, v));
  return wrap;
}

// ------------------------------------------------------------------ cuentas de tiempo
function spTime(v) {
  const { start, end } = v.sprint, now = v.now;
  const len = start && end ? Math.max(1, Math.round((end - start) / SP_DAY)) : 0;
  const elapsed = start ? Math.max(0, Math.min(len || 1e9, Math.floor((now - start) / SP_DAY) + 0)) : 0;
  const late = end && now > end ? Math.ceil((now - end) / SP_DAY) : 0;
  const left = end && !late ? Math.max(0, Math.ceil((end - now) / SP_DAY)) : 0;
  const pct = len ? Math.min(100, Math.round(100 * (now - start) / (end - start))) : 0;
  return { len, elapsed, late, left, pct };
}
const spDone = v => v.total ? Math.round(100 * v.counts.done / v.total) : 0;
const spRemaining = v => v.total - v.counts.done;

function spHead(v) {
  const t = spTime(v);
  const state = t.late ? h('span', { class: 'sp-tag warn' }, `Venció hace ${t.late} ${spPlural(t.late, 'día', 'días')}`)
    : v.sprint.end ? h('span', { class: 'sp-tag ok' }, t.left ? `Quedan ${t.left} ${spPlural(t.left, 'día', 'días')}` : 'Termina hoy') : null;
  return h('div', { class: 'sp-head' }, h('h3', {}, v.sprint.name), state,
    v.sprint.start && v.sprint.end ? h('span', { class: 'sp-sub' }, `${spDate(v.sprint.start)} → ${spDate(v.sprint.end)} · ${t.len} días`) : h('span', { class: 'sp-sub' }, 'Jira no cargó las fechas de este sprint'),
    h('span', { class: 'sp-sub' }, v.subtasks ? `${v.total} actividades (con subtareas)` : `${v.total} tarjetas (sin subtareas)`));
}

const spLegend = () => h('div', { class: 'sp-leg' }, ...[['done', 'Hecho'], ['doing', 'En curso'], ['todo', 'Por hacer']].map(([k, t]) => h('span', {}, h('b', { style: { background: SP_COL[k] } }), t)));
const spBar = (g, flex) => h('div', { class: 'sp-bar', style: { width: flex + '%' } }, ...[['done', g.done], ['doing', g.doing], ['todo', g.todo]].filter(x => x[1] > 0).map(([k, n]) => h('i', { style: { flex: n, background: SP_COL[k] } }, String(n))));

// ------------------------------------------------------------------ A · Panorama
function spPanorama(a, v) {
  const t = spTime(v), c = v.counts, f = v.focus, work = spDone(v), rem = spRemaining(v);
  const gap = t.pct - work;
  let msg;
  if (!v.total) msg = 'El sprint no tiene tarjetas.';
  else if (!rem) msg = 'Todo cerrado.';
  else if (t.late) msg = `El sprint venció y quedan ${rem} sin cerrar.`;
  else if (gap > 10) msg = `Va por detrás del tiempo: ${gap} puntos de diferencia. Para llegar hay que cerrar unas ${Math.ceil(rem / Math.max(1, t.left))} por día.`;
  else if (gap < -10) msg = 'Va más adelantado que el tiempo.';
  else msg = 'Va al ritmo del tiempo.';
  const warn = !!rem && (t.late || gap > 10);
  const seg = (n, k, t2) => n > 0 ? h('i', { style: { flex: n, background: SP_COL[k] } }, `${t2} · ${n}`) : null;
  const pct = n => v.total ? Math.round(100 * n / v.total) + ' %' : '0 %';
  const week = v.closedWeek, prev = v.closedBefore;
  // Lo que está en la mano del equipo (y de Claude): por hacer y en curso. Lo que espera a QA queda aparte, abajo.
  const focus = h('div', { class: 'sp-card' }, h('h4', {}, 'Para trabajar'),
    h('div', { style: { display: 'flex', gap: '40px' } },
      h('div', {}, h('div', { class: 'sp-big' }, String(f.todo)), h('div', { class: 'sp-note' }, 'Por hacer')),
      h('div', {}, h('div', { class: 'sp-big' }, String(f.doing)), h('div', { class: 'sp-note' }, 'En curso'))),
    f.waiting ? h('div', { class: 'sp-note', style: { marginTop: '10px' } }, `Aparte: ${f.waiting} esperan a otros (${f.waitingBy.map(x => `${x.name} ${x.count}`).join(', ')}).`) : null);
  const main = h('div', { class: 'sp-main' }, focus,
    h('div', { class: 'sp-card' + (warn ? ' warn' : '') }, h('h4', {}, 'Tiempo contra trabajo'),
      v.sprint.start && v.sprint.end ? h('div', { style: { marginBottom: '16px' } }, h('div', { class: 'sp-row' }, h('span', {}, 'Tiempo transcurrido'), h('b', {}, t.late ? 'Plazo cumplido' : `${t.elapsed} de ${t.len} días · ${t.pct} %`)),
        h('div', { class: 'sp-track' }, h('i', { style: { width: t.pct + '%', background: '#aab3c9' } }))) : null,
      h('div', {}, h('div', { class: 'sp-row' }, h('span', {}, 'Trabajo cerrado'), h('b', {}, `${c.done} de ${v.total} · ${work} %`)),
        h('div', { class: 'sp-track' }, h('i', { style: { width: work + '%', background: 'var(--ok)' } }))),
      h('div', { class: 'sp-msg' }, warn ? h('span', { style: { color: 'var(--warn)', fontSize: '20px' } }, '⚠') : null, h('span', {}, msg))),
    h('div', { class: 'sp-card' }, h('h4', {}, `Estado de las ${v.total} tarjetas`),
      h('div', { class: 'sp-stack' }, seg(c.done, 'done', 'Hecho'), seg(f.waiting, 'wait', 'Esperan a otros'), seg(f.doing, 'doing', 'En curso'), seg(f.todo, 'todo', 'Por hacer')),
      h('div', { class: 'sp-leg' }, h('span', {}, `${pct(c.done)} hecho`), h('span', {}, `${pct(f.doing)} en curso`), h('span', {}, `${pct(f.todo)} sin empezar`),
        f.waiting ? h('span', {}, `${pct(f.waiting)} esperan a otros (${f.waitingBy.map(x => `${x.name} ${x.count}`).join(', ')})`) : null,
        c.cancelled ? h('span', {}, `${c.cancelled} ${spPlural(c.cancelled, 'cancelada', 'canceladas')} (no cuentan)`) : null)),
    h('div', { class: 'sp-card' }, h('h4', {}, 'Para mirar'),
      ...(v.watch.length ? v.watch.map(w => h('div', { class: 'sp-watch', title: w.summary, onclick: () => openUrl(w.url) },
        h('span', { class: 'k' }, w.key), h('span', { class: 't' }, w.summary),
        h('span', { class: 'r' }, w.reason === 'stalled' ? `${w.status} hace ${w.days} días` : 'Sin asignar'))) : [h('div', { class: 'sp-sub' }, 'Nada parado ni sin dueño.')])));
  const side = h('div', { class: 'sp-side' },
    h('div', { class: 'sp-card' }, h('h4', {}, 'Cerradas esta semana'), h('div', { class: 'sp-big' }, String(week)),
      h('div', { class: 'sp-note' }, week > prev ? `${week - prev} más que la semana anterior` : week < prev ? `${prev - week} menos que la semana anterior` : 'Igual que la semana anterior')),
    h('div', { class: 'sp-card' }, h('h4', {}, 'Sin asignar'), h('div', { class: 'sp-big' }, String(v.unassigned)), h('div', { class: 'sp-note' }, v.unassigned ? 'Por hacer o en curso, sin dueño' : 'Todo lo que se trabaja tiene dueño')),
    v.points.rated ? h('div', { class: 'sp-card' }, h('h4', {}, 'Puntos'), h('div', { class: 'sp-big' }, `${+v.points.done.toFixed(1)} `, h('small', {}, `de ${+v.points.total.toFixed(1)}`)),
      h('div', { class: 'sp-note' }, `${v.points.rated} de ${v.total} tarjetas tienen estimación`)) : null,
    v.sprint.goal ? h('div', { class: 'sp-card' }, h('h4', {}, 'Objetivo del sprint'), h('div', { style: { font: '14px/1.5 var(--sans)', whiteSpace: 'pre-wrap' } }, v.sprint.goal)) : null);
  return h('div', { class: 'sp-cols' }, main, side);
}

// ------------------------------------------------------------------ B · Ritmo
function spRitmo(v) {
  const t = spTime(v), rem = spRemaining(v);
  const days = v.days || [];
  if (!v.sprint.start || !v.sprint.end || !days.length) return h('div', { class: 'sp-empty' }, 'Sin fechas de inicio y fin no se puede dibujar el ritmo.');
  const idx = days.length - 1;                       // hoy, contado desde el inicio
  const total = Math.max(t.len, idx);
  const rate = idx > 0 ? v.counts.done / idx : v.counts.done; // cerradas por día hasta hoy
  const need = t.late ? null : rem / Math.max(1, t.left);
  const endRem = t.late ? rem : Math.max(0, Math.round(rem - rate * Math.max(0, total - idx)));
  const kpi = (title, big, small, warn) => h('div', { class: 'sp-card' + (warn ? ' warn' : '') }, h('h4', {}, title), h('div', { class: 'sp-big' }, ...big), h('div', { class: 'sp-note' }, small));
  const unit = s => h('small', {}, ' ' + s);
  const f1 = n => (Math.round(n * 10) / 10).toString().replace('.', ',');
  const kpis = h('div', { class: 'sp-kpis' },
    kpi('Sin cerrar', [String(rem)], `de ${v.total}`),
    kpi('Ritmo hasta hoy', [f1(rate), unit('por día')], `${v.counts.done} cerradas en ${idx} ${spPlural(idx, 'día', 'días')}`),
    kpi('Ritmo necesario', need == null ? ['—'] : [f1(need), unit('por día')], need == null ? 'El plazo ya pasó' : `${rem} en ${t.left} ${spPlural(t.left, 'día', 'días')}`),
    kpi(t.late ? 'Quedan' : 'A este ritmo', t.late ? [String(rem), unit('sin cerrar')] : ['~' + endRem, unit('sin cerrar')], t.late ? 'pasado el plazo' : `el ${spDate(v.sprint.end)}, si nada cambia`, !!endRem));
  // Burndown: SVG con solo números y fechas (nada del usuario), por eso se arma como texto.
  const W = 800, H = 400, L = 44, R = 20, T = 16, B = 60, pw = W - L - R, ph = H - T - B;
  const X = d => L + pw * d / total, step = Math.max(1, Math.ceil(v.total / 4)), ymax = step * 4;
  const Y = n => T + ph * (1 - n / ymax);
  const real = days.map((d, i) => `${X(i).toFixed(1)},${Y(d.remaining).toFixed(1)}`).join(' ');
  const every = Math.max(1, Math.ceil(total / 7));
  let g = '';
  for (let k = 0; k <= 4; k++) g += `<line x1="${L}" x2="${W - R}" y1="${Y(k * step)}" y2="${Y(k * step)}" stroke="var(--line)"/><text x="${L - 8}" y="${Y(k * step) + 4}" fill="var(--mute)" font-size="12" text-anchor="end">${k * step}</text>`;
  for (let i = 0; i <= total; i += every) g += `<text x="${X(i)}" y="${H - B + 24}" fill="var(--mute)" font-size="12" text-anchor="middle">${spDate(v.sprint.start + i * SP_DAY)}</text>`;
  const last = days[idx];
  g += `<line x1="${X(0)}" y1="${Y(v.total)}" x2="${X(t.len)}" y2="${Y(0)}" stroke="var(--mute)" stroke-width="2" stroke-dasharray="8 6"/>`;
  g += `<line x1="${X(idx)}" x2="${X(idx)}" y1="${T}" y2="${T + ph}" stroke="var(--mute)" stroke-dasharray="2 4"/><text x="${X(idx) + 6}" y="${T + 14}" fill="var(--fg)" font-size="12">hoy</text>`;
  if (!t.late && idx < total) g += `<polyline points="${X(idx)},${Y(last.remaining)} ${X(total)},${Y(endRem)}" fill="none" stroke="var(--warn)" stroke-width="2" stroke-dasharray="2 5" stroke-linecap="round"/><circle cx="${X(total)}" cy="${Y(endRem)}" r="5" fill="var(--warn)" stroke="var(--panel)" stroke-width="2"/><text x="${X(total) - 8}" y="${Y(endRem) + 24}" fill="var(--fg)" font-size="13" text-anchor="end">Proyección · ~${endRem}</text>`;
  g += `<polyline points="${real}" fill="none" stroke="var(--accent)" stroke-width="2.5" stroke-linejoin="round" stroke-linecap="round"/><circle cx="${X(idx)}" cy="${Y(last.remaining)}" r="5" fill="var(--accent)" stroke="var(--panel)" stroke-width="2"/><text x="${X(idx) - 10}" y="${Y(last.remaining) - 14}" fill="var(--fg)" font-size="13" font-weight="700" text-anchor="end">Real · ${last.remaining}</text>`;
  const burn = h('div', { class: 'sp-card sp-chart', style: { flex: '1', minWidth: '0' } }, h('h4', {}, 'Tarjetas sin cerrar, día por día'),
    h('div', { html: `<svg viewBox="0 0 ${W} ${H - B + 30}" role="img" aria-label="Burndown: ${last.remaining} sin cerrar hoy, ideal 0 al final">${g}</svg>` }),
    h('div', { class: 'sp-leg' }, h('span', {}, h('b', { style: { background: 'var(--accent)' } }), 'Real'), h('span', {}, h('b', { style: { background: 'var(--mute)' } }), 'Ideal'), t.late ? null : h('span', {}, h('b', { style: { background: 'var(--warn)' } }), 'Proyección al ritmo actual')),
    h('div', { class: 'sp-note' }, 'Se arma con la fecha en que se cerró cada tarjeta. No ve las que se sumaron o se sacaron a mitad del sprint.'));
  // Cerradas por día.
  const bw = 358, bh = 220, base = 180, gap = bw / Math.max(1, days.length), mx = Math.max(1, ...days.map(d => d.closed));
  let b = `<line x1="14" x2="${bw + 14}" y1="${base}" y2="${base}" stroke="var(--line)"/>`;
  days.forEach((d, i) => {
    const n = d.closed, hh = Math.round(120 * n / mx), x = 14 + i * gap + gap * 0.15, w = gap * 0.7;
    if (n) b += `<rect x="${x}" y="${base - hh}" width="${w}" height="${hh}" rx="3" fill="var(--ok)"/><text x="${x + w / 2}" y="${base - hh - 6}" fill="var(--fg)" font-size="12" text-anchor="middle">${n}</text>`;
    if (days.length <= 16 || i % 2 === 0) b += `<text x="${x + w / 2}" y="${base + 18}" fill="var(--mute)" font-size="11" text-anchor="middle">${new Date(d.day).getDate()}</text>`;
  });
  const avg = v.counts.done / Math.max(1, idx); // el mismo ritmo que muestra el cuadro de arriba
  b += `<line x1="14" x2="${bw + 14}" y1="${base - 120 * avg / mx}" y2="${base - 120 * avg / mx}" stroke="var(--mute)" stroke-dasharray="4 4"/>`;
  const bars = h('div', { class: 'sp-card sp-chart', style: { width: '400px', flex: 'none' } }, h('h4', {}, 'Cerradas por día'),
    h('div', { html: `<svg viewBox="0 0 ${bw + 28} ${bh}" role="img" aria-label="Tarjetas cerradas por día">${b}</svg>` }),
    h('div', { class: 'sp-note' }, `Promedio ${f1(avg)} por día`));
  return h('div', { class: 'sp-main' }, kpis, h('div', { class: 'sp-cols' }, burn, bars));
}

// ------------------------------------------------------------------ C · Equipo
function spEquipo(v) {
  const t = spTime(v);
  const total = Math.max(1, ...v.byPerson.map(g => g.todo + g.doing + g.done), ...v.byModule.map(g => g.todo + g.doing + g.done));
  const rows = (list, whole) => list.map(g => {
    const n = g.todo + g.doing + g.done;
    return h('div', { class: 'sp-grp' }, h('span', { class: 'n', title: g.name, style: g.name === 'Sin asignar' ? { color: 'var(--warn)' } : null }, g.name),
      h('div', { class: 'a' }, spBar(g, 100 * n / total)), h('span', { class: 't' }, whole ? `${g.done} de ${n}` : `${n} en total`));
  });
  const tl = v.sprint.start && v.sprint.end ? h('div', { class: 'sp-card' }, h('h4', {}, 'Línea de tiempo'),
    h('div', { class: 'sp-tl' }, ...Array.from({ length: t.len }, (_, i) => h('i', { class: i < Math.floor((v.now - v.sprint.start) / SP_DAY) + 1 && !t.late ? 'p' : t.late ? 'p' : '' })),
      t.late ? null : [h('div', { class: 'nl', style: { left: t.pct + '%' } }, `hoy · ${spDate(v.now)}`), h('div', { class: 'now', style: { left: t.pct + '%' } })]),
    h('div', { class: 'sp-row', style: { marginTop: '10px', color: 'var(--mute)', fontSize: '12px' } }, h('span', {}, `${spDate(v.sprint.start)} · inicio`),
      h('span', {}, t.late ? `venció hace ${t.late} ${spPlural(t.late, 'día', 'días')} · ${v.counts.done} de ${v.total} cerradas` : `${t.elapsed} de ${t.len} días pasaron · ${v.counts.done} de ${v.total} cerradas`), h('span', {}, `${spDate(v.sprint.end)} · fin`))) : null;
  return h('div', { class: 'sp-main' }, tl,
    h('div', { class: 'sp-two' },
      h('div', { class: 'sp-card' }, h('h4', {}, 'Por persona'), spLegend(), h('div', { style: { height: '8px' } }), ...rows(v.byPerson, false)),
      h('div', { class: 'sp-card' }, h('h4', {}, 'Por módulo'), spLegend(), h('div', { style: { height: '8px' } }), ...rows(v.byModule, true),
        h('div', { class: 'sp-note' }, 'El módulo sale del prefijo del título (CLI, CIR, INV…), igual que en «Mi foco».'))));
}
