// Consumo de las cuentas: un solo botón arriba y un panel con una tarjeta por cuenta (límite de 5 horas,
// semanal, reinicios y pico). Desde acá también se da de alta una cuenta nueva. Usa h, S, api, modal, toast,
// fail, confirmBox, newSessionDialog, refresh y COLORS del script principal: solo se tocan al llamar.
// Los límites salen de lo que Claude Code le pasa a la statusline: no se leen credenciales.

const usageCss = document.createElement('style');
usageCss.textContent = `
.uwin{width:min(1040px,94vw);max-height:88vh;display:flex;flex-direction:column;background:var(--panel);border:1px solid var(--line);border-radius:12px;box-shadow:0 20px 60px rgba(0,0,0,.6);overflow:hidden}
.uwin .uh{display:flex;align-items:center;gap:8px;padding:14px 18px 4px;font:700 15px var(--sans)}
.uwin .us{padding:0 18px 12px;color:var(--mute);font:12.5px var(--sans)}
.ugrid{padding:4px 18px 18px;display:grid;grid-template-columns:repeat(auto-fit,minmax(300px,1fr));gap:14px;overflow:auto}
.ucard{border:1px solid var(--line);border-radius:12px;background:var(--panel2);padding:14px 16px;display:flex;flex-direction:column;gap:12px;border-top:3px solid var(--c)}
.ucard .t{display:flex;align-items:center;gap:8px;font:700 13.5px var(--sans)}
.ucard .t i{width:10px;height:10px;border-radius:50%;background:var(--c)}
.ucard .live{margin-left:auto;font:600 10.5px var(--mono);color:var(--mute);display:inline-flex;align-items:center;gap:5px}
.ucard .live::before{content:"";width:7px;height:7px;border-radius:50%;background:var(--dim)}
.ucard .live.on::before{background:var(--ok)}
.ucard .big{font:700 34px var(--mono);line-height:1}.ucard .big small{font-size:15px;color:var(--mute)}
.ucard .sub{color:var(--mute);font:11.5px var(--mono)}
.umeter{display:flex;flex-direction:column;gap:4px}
.umeter .ml{display:flex;justify-content:space-between;font:600 12px var(--sans);color:var(--mute)}
.umeter .ml b{font:700 12px var(--mono);color:var(--fg)}
.ubar{height:7px;border-radius:4px;background:var(--line);overflow:hidden}
.ubar i{display:block;height:100%;border-radius:4px;background:var(--ok)}
.ubar i.hi{background:var(--warn)}.ubar i.max{background:var(--bad)}
.ukv{display:grid;grid-template-columns:1fr 1fr;gap:8px 14px;border-top:1px solid var(--line);padding-top:10px}
.ukv div small{display:block;color:var(--dim);font:11px var(--sans)}.ukv div b{font:700 12.5px var(--mono)}
.uact{display:flex;gap:8px;align-items:center;border-top:1px solid var(--line);padding-top:10px;color:var(--mute);font:12px var(--sans)}
.uadd{border:2px dashed var(--line);border-radius:12px;background:none;color:var(--accent);cursor:pointer;min-height:180px;font:700 13.5px var(--sans);display:flex;flex-direction:column;align-items:center;justify-content:center;gap:6px}
.uadd:hover{background:var(--hover)}
.uadd small{color:var(--mute);font:500 12px var(--sans);max-width:220px;text-align:center}
.acct i+i{margin-left:-3px}
`;
document.head.append(usageCss);

const usageOf = p => {
  const u = S.usage[p.name] || {};
  const lim = k => (typeof u[k]?.pct === 'number' ? { pct: u[k].pct, at: u[k].resets_at } : null);
  const expired = l => l && l.at && l.at * 1000 <= Date.now();
  const five = lim('five_hour'), week = lim('seven_day');
  return { five, week, expired, at: u.at || 0 };
};
const usageLevel = pct => (pct >= 90 ? 'max' : pct >= 70 ? 'hi' : '');
const usageIn = at => {
  const min = Math.round((at * 1000 - Date.now()) / 60000);
  if (min <= 0) return 'ya se renovó';
  if (min < 60) return `${min} min`;
  if (min < 1440) return `${Math.floor(min / 60)} h ${String(min % 60).padStart(2, '0')} min`;
  return `${Math.floor(min / 1440)} d ${Math.floor((min % 1440) / 60)} h`;
};

// El botón de la barra superior: un punto por cuenta y el consumo más alto.
function usageButton() {
  let worst = null;
  const tip = [];
  for (const p of S.profiles) {
    const { five, week, expired } = usageOf(p);
    const f = five && !expired(five) ? five.pct : null, w = week && !expired(week) ? week.pct : null;
    const n = S.sessions.filter(s => s.profile === p.name && s.alive).length;
    tip.push(`${p.label || p.name}: ${n} ${n === 1 ? 'sesión' : 'sesiones'} · 5 h ${f != null ? Math.round(f) + '%' : '—'} · sem ${w != null ? Math.round(w) + '%' : '—'}`);
    for (const v of [f, w]) if (v != null && (worst == null || v > worst)) worst = v;
  }
  return h('button', { class: 'acct', title: tip.join('\n') + '\nClic: ver el detalle', onclick: usageDialog },
    ...S.profiles.map(p => h('i', { style: { background: p.color } })), 'Consumo',
    worst != null ? h('span', { class: 'use' + (worst >= 90 ? ' max' : worst >= 70 ? ' hi' : '') }, Math.round(worst) + '%') : null);
}

function usageDialog() {
  document.querySelector('.uveil')?.remove();
  const grid = h('div', { class: 'ugrid' });
  const meter = (label, l, exp) => {
    const none = !l, pct = none ? 0 : exp(l) ? 0 : l.pct;
    return h('div', { class: 'umeter' }, h('div', { class: 'ml' }, label, h('b', {}, none ? '—' : Math.round(pct) + '%')),
      h('div', { class: 'ubar' }, h('i', { class: usageLevel(pct), style: { width: Math.min(pct, 100) + '%' } })));
  };
  const card = p => {
    const { five, week, expired, at } = usageOf(p);
    const n = S.sessions.filter(s => s.profile === p.name && s.alive).length;
    const pct = five ? (expired(five) ? 0 : five.pct) : null, wpct = week ? (expired(week) ? 0 : week.pct) : null;
    const peak = Math.max(pct ?? 0, wpct ?? 0);
    const fresh = at && Date.now() / 1000 - at < 600;
    return h('div', { class: 'ucard', style: { '--c': p.color } },
      h('div', { class: 't' }, h('i'), p.label || p.name, h('span', { class: 'live' + (fresh ? ' on' : '') }, fresh ? 'en vivo' : at ? 'hace ' + Math.max(1, Math.round((Date.now() / 1000 - at) / 60)) + ' min' : 'sin datos')),
      h('div', {}, h('div', { class: 'big' }, pct != null ? Math.round(pct) : '—', h('small', {}, pct != null ? ' %' : '')),
        h('div', { class: 'sub' }, `uso 5 h · semana ${wpct != null ? Math.round(wpct) + '%' : '—'}`)),
      meter('5 horas', five, expired), meter('Semana', week, expired),
      !five && !week ? h('div', { class: 'sub' }, 'Los límites aparecen cuando una sesión de esta cuenta responde.') : null,
      h('div', { class: 'ukv' },
        h('div', {}, h('small', {}, 'reinicio 5 h'), h('b', {}, five?.at ? usageIn(five.at) : '—')),
        h('div', {}, h('small', {}, 'reinicio semana'), h('b', {}, week?.at ? usageIn(week.at) : '—')),
        h('div', {}, h('small', {}, 'pico'), h('b', {}, five || week ? Math.round(peak) + '%' : '—')),
        h('div', {}, h('small', {}, 'sesiones abiertas'), h('b', {}, String(n)))),
      h('div', { class: 'uact' },
        h('button', { class: 'btn', onclick: () => { veil.remove(); newSessionDialog({ profile: p.name }); } }, '+ Nueva sesión'),
        p.extra ? h('button', { class: 'btn', title: 'Quita la cuenta de la lista. No borra su carpeta ni su login.', onclick: async () => {
          if (!await confirmBox(`¿Quitar la cuenta "${p.label || p.name}" de la lista? Su carpeta y su login no se borran.`, 'Quitar cuenta', { danger: true })) return;
          try { await api('DELETE', '/api/profiles/' + p.name); await refresh(); paint(); } catch (e) { fail(e); }
        } }, 'Quitar') : null));
  };
  const paint = () => grid.replaceChildren(...S.profiles.map(card),
    h('button', { class: 'uadd', onclick: async () => { if (await addAccountDialog()) { await refresh(); paint(); } } }, '+ Agregar cuenta', h('small', {}, 'Una cuenta más de Claude, con su propio login y su propio consumo.')));
  const veil = h('div', { class: 'veil uveil' },
    h('div', { class: 'uwin', role: 'dialog', 'aria-label': 'Consumo de las cuentas' },
      h('div', { class: 'uh' }, h('span', { class: 'grow' }, 'Consumo de las cuentas'), h('button', { class: 'ib', title: 'Cerrar (Esc)', onclick: () => close() }, '✕')),
      h('div', { class: 'us' }, 'Límites actuales y reinicios de cada cuenta de Claude. Se actualizan cada vez que una sesión responde.'), grid));
  const close = () => { S.onUsage = null; veil.remove(); };
  veil._cancel = close;
  closeOnBackdrop(veil, close);
  S.onUsage = paint;
  paint();
  document.body.append(veil);
}

// Alta de una cuenta: crea su carpeta de configuración. El login lo hace claude la primera vez que se abre
// una sesión con esa cuenta (con /login en la terminal).
async function addAccountDialog() {
  const slug = t => t.toLowerCase().normalize('NFD').replace(/[̀-ͯ]/g, '').replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '').slice(0, 24);
  let color = COLORS[S.profiles.length % COLORS.length], touched = false;
  const label = h('input', { placeholder: 'ej. Trabajo', spellcheck: 'false' });
  const name = h('input', { placeholder: 'trabajo', spellcheck: 'false' });
  label.addEventListener('input', () => { if (!touched) name.value = slug(label.value); });
  name.addEventListener('input', () => { touched = true; });
  const share = h('input', { type: 'checkbox', checked: true });
  const sw = h('div', { class: 'st-swatches' });
  const paint = () => sw.replaceChildren(...COLORS.map(c => h('button', { class: 'st-swatch' + (c === color ? ' on' : ''), type: 'button', style: { background: c }, 'aria-label': 'Color ' + c, onclick: () => { color = c; paint(); } })));
  paint();
  const res = await modal('Agregar cuenta', [
    h('div', { class: 'field' }, h('label', {}, 'Nombre que se ve'), label),
    h('div', { class: 'field' }, h('label', {}, 'Identificador (minúsculas, números y guiones)'), name),
    h('div', { class: 'field' }, h('label', {}, 'Color'), sw),
    h('label', { style: { display: 'flex', gap: '8px', alignItems: 'flex-start', cursor: 'pointer' } }, share,
      h('span', {}, 'Compartir skills, agentes, comandos, plugins y ajustes con ~/.claude. ', h('span', { class: 'muted' }, 'Son enlaces: la cuenta ve lo mismo sin copiar nada.'))),
    h('p', { class: 'muted', style: { margin: 0 } }, 'Después de crearla, abrí una sesión con esa cuenta y escribí /login para iniciar sesión. Ahí empieza a mostrar su consumo.'),
  ], 'Crear cuenta', async () => {
    try { await api('POST', '/api/profiles', { name: name.value, label: label.value, color, share: share.checked }); return true; } catch (e) { fail(e); return undefined; }
  });
  if (res) toast('Cuenta creada. Abrí una sesión con ella e iniciá sesión con /login', 'var(--ok)');
  return !!res;
}
