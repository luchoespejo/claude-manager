'use strict';
// ------------------------------------------------------------------ acciones y revisores de la bandeja de PRs
// Lo que escribe en GitHub (comentar, aprobar, pedir cambios, mergear) y los agentes revisores. Todo lo que publica pasa
// por un cuadro que muestra el texto o la acción exacta: nada sale a GitHub de un clic. Un agente revisor es una sesión de
// Claude más, con su rol, su skill y su cuenta: propone y la persona decide. Usa lo de prs-bandeja.js (pbLoad, pbHide…)
// y del resto de los scripts (h, api, modal, folderField, toast, fail, S…), que se resuelven al llamar.

const pbActCss = document.createElement('style');
pbActCss.textContent = `
.pbact{display:flex;flex-wrap:wrap;gap:8px;padding:10px 14px;border-bottom:1px solid var(--line)}
.pbact .grow{flex:1}
.pbdlg{display:flex;flex-direction:column;gap:12px;min-width:min(560px,80vw);padding:14px 16px}
.pbdlg textarea{min-height:140px;font:13px/1.45 var(--mono);resize:vertical}
.pbdlg textarea.big{min-height:260px}
.pbdlg .who{font:12.5px var(--sans);color:var(--mute)}
.pbdlg .who b{color:var(--fg)}
.pbdlg .note{font:12px var(--sans);color:var(--mute)}
.pbdlg .warn{font:12.5px var(--sans);color:var(--warn)}
.pbdlg .bad{font:12.5px var(--sans);color:var(--bad)}
.pbdlg .opts{display:flex;flex-direction:column;gap:6px}
.pbdlg .opts label{display:flex;gap:8px;align-items:baseline;cursor:pointer}
.pbdlg .opts small{color:var(--mute)}
.pbdlg .two{display:grid;grid-template-columns:1fr 1fr;gap:10px}
.pbrev{display:flex;flex-direction:column;gap:10px}
.pbrev textarea{min-height:110px;font:12.5px/1.45 var(--mono);resize:vertical}
.pbrev .three{display:grid;grid-template-columns:repeat(3,1fr);gap:10px}
.pbrev .hd{display:flex;gap:8px;align-items:center}
.pbrev .hd input{flex:1;font-weight:600}
`;
document.head.append(pbActCss);

const PB_SAFE = 'Regla: no publiques nada en GitHub (comentarios, aprobación, pedido de cambios ni merge) sin mostrarme antes el texto exacto y esperar mi OK.';
// Sin revisores configurados igual se puede revisar: con la skill /review-pr y sin rol.
const PB_DEFAULT_REVIEWER = { name: 'Revisión estándar', skill: '/review-pr', prompt: '' };
const pbReviewers = () => S.settings?.prReviewers || [];
const pbPrPath = p => { const [o, r] = p.repo.split('/'); return `/api/prs/${encodeURIComponent(o)}/${encodeURIComponent(r)}/${p.number}`; };

// El primer mensaje del revisor. La skill va primero: Claude Code solo la toma como comando si el mensaje empieza con ella,
// y lo que sigue le llega como argumentos (el rol, el contexto y la regla de no publicar).
function pbAgentPrompt(p, rv) {
  return [
    rv.skill ? `${rv.skill} ${p.url}` : `Revisá el pull request ${p.url}`,
    rv.prompt || null,
    `PR: ${p.repo} #${p.number} · «${p.title}» (${p.head} → ${p.base}), de ${p.author}.`,
    PB_SAFE,
  ].filter(Boolean).join('\n\n');
}

// ---------------------------------------------------------------- menú
function pbReviewItems(p) {
  const list = pbReviewers().length ? pbReviewers() : [PB_DEFAULT_REVIEWER];
  const open = S.sessions.filter(s => s.kind === 'claude' && s.alive);
  return [
    { header: 'Abrir una sesión que revise' },
    ...list.map(rv => ({ label: rv.name, key: rv.skill || '', run: () => pbAgentDialog(p, rv) })),
    '-',
    { label: 'Mandar a una sesión abierta', sub: () => open.length
      ? [{ header: 'El mismo pedido, como mensaje' }, ...open.slice(0, 25).map(s => ({ label: s.name, key: s.state || '', run: () => pbSendDialog(p, s, list[0]) }))]
      : [{ label: 'No hay sesiones de Claude abiertas', disabled: true }] },
    { label: 'Configurar revisores…', run: () => settingsDialog('prrev') },
  ];
}
function pbActionItems(p) {
  return [
    { label: 'Comentar…', run: () => pbReviewDialog(p, 'comment') },
    { label: 'Aprobar…', run: () => pbReviewDialog(p, 'approve') },
    { label: 'Pedir cambios…', run: () => pbReviewDialog(p, 'request_changes') },
    { label: 'Mergear…', run: () => pbMergeDialog(p) },
  ];
}

// ---------------------------------------------------------------- revisión manual
const PB_EVENTS = {
  comment: ['Comentar', 'Publicar comentario', 'Se publica como comentario de revisión en el PR.'],
  approve: ['Aprobar', 'Aprobar en GitHub', 'Queda tu aprobación en el PR. El texto es opcional.'],
  request_changes: ['Pedir cambios', 'Pedir cambios en GitHub', 'El PR queda bloqueado hasta que el autor responda o descartes tu revisión.'],
};
async function pbReviewDialog(p, event, text = '') {
  const [title, ok, note] = PB_EVENTS[event];
  const mineWarn = p.mine && event !== 'comment' ? h('div', { class: 'warn' }, 'Es tu propio PR: GitHub no deja aprobar ni pedir cambios en un PR propio.') : null;
  const body = h('textarea', { spellcheck: 'true', placeholder: event === 'approve' ? 'Opcional' : 'Qué querés decir' }, text);
  const v = await modal(`${title} · ${p.repo} #${p.number}`, [h('div', { class: 'pbdlg' },
    h('div', { class: 'who' }, h('b', {}, p.title), ` · ${p.head} → ${p.base}`),
    mineWarn, body, h('div', { class: 'note' }, note))], ok, async () => {
    if (event !== 'approve' && !body.value.trim()) { toast('Falta el texto', 'var(--bad)'); return undefined; }
    try { await api('POST', pbPrPath(p) + '/review', { event, body: body.value }); return true; } catch (e) { fail(e); return undefined; }
  }, { danger: event === 'request_changes' });
  if (v) { toast(`${title}: listo en GitHub`); pbLoad(true); }
}

// ---------------------------------------------------------------- merge
async function pbMergeDialog(p) {
  // Lo que bloquea seguro se dice y no deja seguir; lo demás se avisa. GitHub igual hace cumplir sus reglas de rama.
  const block = p.draft ? 'Es un borrador: pasalo a «listo para revisar» en GitHub antes de mergear.'
    : p.mergeable === 'conflicts' ? 'Tiene conflictos con ' + p.base + ': hay que resolverlos antes.' : '';
  const warns = [
    p.checks === 'failure' ? 'Los checks fallan.' : null,
    p.checks === 'pending' ? 'Hay checks todavía en curso.' : null,
    p.review === 'changes' ? 'Alguien pidió cambios.' : p.review !== 'approved' ? 'No tiene una aprobación.' : null,
  ].filter(Boolean);
  let method = pref.get('pbmerge', 'merge');
  const opt = (v, t, sub) => h('label', {}, h('input', { type: 'radio', name: 'pbm', checked: method === v, onchange: () => { method = v; } }), h('span', {}, h('b', {}, t), ' ', h('small', {}, sub)));
  const del = h('input', { type: 'checkbox', checked: pref.get('pbmergedel', true) });
  const v = await modal(`Mergear ${p.repo} #${p.number}`, [h('div', { class: 'pbdlg' },
    h('div', { class: 'who' }, h('b', {}, p.title), ` · ${p.head} → `, h('b', {}, p.base)),
    block ? h('div', { class: 'bad' }, '✕ ' + block) : null,
    ...warns.map(w => h('div', { class: 'warn' }, '⚠ ' + w)),
    h('div', { class: 'opts' },
      opt('merge', 'Merge commit', 'conserva todos los commits'),
      opt('squash', 'Squash', 'un solo commit en ' + p.base),
      opt('rebase', 'Rebase', 'los commits uno detrás del otro, sin merge')),
    h('label', { class: 'note' }, del, ' Borrar la rama ', h('code', {}, p.head), ' en GitHub después'))],
  block ? 'No se puede mergear' : `Mergear en ${p.base}`, async () => {
    if (block) return undefined;
    try {
      await api('POST', pbPrPath(p) + '/merge', { method, deleteBranch: del.checked });
      pref.set('pbmerge', method); pref.set('pbmergedel', del.checked);
      return true;
    } catch (e) { fail(e); return undefined; }
  }, { danger: warns.length > 0 });
  if (v) { toast(`#${p.number} mergeado en ${p.base}`); pbLoad(true); }
}

// ---------------------------------------------------------------- agente revisor
// Carpeta de partida: la última usada con ese repo, o una sesión abierta en una carpeta con el nombre del repo, o la de
// por defecto, o la de la sesión elegida. El /review-pr no toca la carpeta (trabaja con gh), así que cualquier carpeta sirve; la del repo le da
// contexto para leer el código alrededor del diff.
function pbAgentDir(p) {
  const name = p.repo.split('/')[1].toLowerCase();
  const same = S.sessions.find(s => (s.cwd || '').replace(/\/$/, '').split('/').pop().toLowerCase() === name);
  return pref.get('pbdir:' + p.repo, '') || same?.cwd || S.settings.defaultCwd || sessionById(S.sel)?.cwd || '';
}
async function pbAgentDialog(p, rv) {
  const folder = folderField(pbAgentDir(p));
  const profile = rv.profile && S.profiles.some(x => x.name === rv.profile) ? rv.profile : sessionById(S.sel)?.profile || S.profiles[0]?.name;
  const prof = h('select', {}, S.profiles.map(x => h('option', { value: x.name, selected: x.name === profile }, x.label || x.name)));
  const name = h('input', { value: `PR #${p.number} · ${p.repo.split('/')[1]} · ${rv.name}`.slice(0, 60) });
  const prompt = h('textarea', { class: 'big', spellcheck: 'false' }, pbAgentPrompt(p, rv));
  const v = await modal(`Revisar ${p.repo} #${p.number} con «${rv.name}»`, [h('div', { class: 'pbdlg' },
    h('div', { class: 'field' }, h('label', {}, 'Carpeta'), folder.input, folder.dirs),
    h('div', { class: 'two' }, h('div', { class: 'field' }, h('label', {}, 'Cuenta de Claude'), prof), h('div', { class: 'field' }, h('label', {}, 'Nombre de la sesión'), name)),
    h('div', { class: 'field' }, h('label', {}, 'Primer mensaje (editable)'), prompt),
    h('div', { class: 'note' }, (rv.model || rv.effort ? `Modelo ${rv.model || 'de la cuenta'} · esfuerzo ${rv.effort || 'de la cuenta'}. ` : '') +
      'La sesión se abre como cualquier otra: la ves trabajar y le podés hablar.'))], 'Abrir sesión', async () => {
    const cwd = folder.input.value.trim();
    if (!cwd) { toast('Falta la carpeta', 'var(--bad)'); return undefined; }
    try {
      const s = await api('POST', pbPrPath(p) + '/agent', { workspace: activeWs(), profile: prof.value, cwd, name: name.value.trim(), model: rv.model || '', effort: rv.effort || '', prompt: prompt.value });
      pref.set('pbdir:' + p.repo, cwd);
      return s;
    } catch (e) { fail(e); return undefined; }
  });
  if (v) { pbHide(); document.querySelector('.veil .modal.wide')?.closest('.veil')?._cancel?.(); await refresh(); select(v.id); }
}
async function pbSendDialog(p, s, rv) {
  const text = h('textarea', { class: 'big', spellcheck: 'false' }, pbAgentPrompt(p, rv));
  const v = await modal(`Mandar #${p.number} a «${s.name}»`, [h('div', { class: 'pbdlg' }, text,
    h('div', { class: 'note' }, 'Le llega como si lo escribieras vos. Si está trabajando, lo toma al terminar su turno.'))], 'Mandar', async () => {
    try { await api('POST', pbPrPath(p) + '/send', { session: s.id, text: text.value }); return true; } catch (e) { fail(e); return undefined; }
  });
  if (v) { toast(`Mandado a «${s.name}»`); pbHide(); document.querySelector('.veil .modal.wide')?.closest('.veil')?._cancel?.(); select(s.id); }
}

// ---------------------------------------------------------------- ajustes: revisores
// Se edita una copia y nada se guarda hasta «Guardar»; el servidor normaliza (nombre repetido, skill o modelo inválido).
function pbReviewersPanel() {
  const host = h('div', { class: 'st-stack' });
  let list = structuredClone(pbReviewers());
  const field = (label, el) => h('div', { class: 'field' }, h('label', {}, label), el);
  const paint = () => {
    const cards = list.map((rv, i) => {
      const set = k => e => { rv[k] = e.target.value; };
      const nameIn = h('input', { value: rv.name, placeholder: 'Nombre (ej. Senior .NET)', oninput: set('name') });
      const prompt = h('textarea', { spellcheck: 'false', placeholder: 'Quién es y qué tiene que mirar. Ej.: Sos un revisor senior de .NET y Angular. Mirá seguridad, manejo de errores y tests; señalá lo que bloquea y separalo de lo opcional.', oninput: set('prompt') }, rv.prompt || '');
      const skill = h('input', { value: rv.skill || '', placeholder: '/review-pr', spellcheck: 'false', oninput: set('skill') });
      const prof = h('select', { onchange: set('profile') }, h('option', { value: '' }, 'Elegir al lanzar'), S.profiles.map(x => h('option', { value: x.name, selected: x.name === rv.profile }, x.label || x.name)));
      const model = h('select', { onchange: set('model') }, MODEL_CHOICES.map(([v, t]) => h('option', { value: v, selected: v === (rv.model || '') }, t)));
      const effort = h('select', { onchange: set('effort') }, EFFORT_CHOICES.map(([v, t]) => h('option', { value: v, selected: v === (rv.effort || '') }, t)));
      return stGroup('', h('div', { class: 'pbrev' },
        h('div', { class: 'hd' }, nameIn,
          h('button', { class: 'btn', title: 'Subir', disabled: i === 0, onclick: () => { [list[i - 1], list[i]] = [list[i], list[i - 1]]; paint(); } }, '↑'),
          h('button', { class: 'btn', onclick: () => { list.splice(i, 1); paint(); } }, 'Quitar')),
        field('Rol y prompt', prompt),
        h('div', { class: 'three' }, field('Skill', skill), field('Cuenta de Claude', prof), field('Modelo', model)),
        h('div', { class: 'three' }, field('Esfuerzo', effort))));
    });
    host.replaceChildren(
      list.length ? null : h('p', { class: 'st-sub' }, 'Sin revisores: «Revisar con…» ofrece la revisión estándar (/review-pr, sin rol).'),
      ...cards,
      h('div', { style: { display: 'flex', gap: '8px' } },
        h('button', { class: 'btn', onclick: () => { list.push({ name: '', prompt: '', skill: '/review-pr', profile: '', model: '', effort: '' }); paint(); } }, '+ Agregar revisor'),
        h('div', { style: { flex: 1 } }),
        h('button', { class: 'primary', onclick: async () => {
          try {
            const r = await api('PUT', '/api/settings', { prReviewers: list.filter(x => x.name.trim()) });
            S.settings = { ...S.settings, prReviewers: r.prReviewers };
            list = structuredClone(r.prReviewers); paint(); toast('Revisores guardados');
          } catch (e) { fail(e); }
        } }, 'Guardar')));
  };
  paint();
  return host;
}
