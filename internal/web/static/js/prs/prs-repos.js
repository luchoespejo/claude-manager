'use strict';
// ------------------------------------------------------------------ selector de repos de la bandeja de PRs
// Elegir qué se ve de cada dueño. Dos modos por dueño (ver ghpr.Hidden):
//  - «Todos menos los ocultos»: lo destildado se oculta y un repo nuevo aparece solo.
//  - «Solo los tildados»: se ve solo lo tildado y un repo nuevo no aparece hasta tildarlo. Sirve para una organización con
//    muchos repos de los que interesan pocos.
// Se edita una copia y se guarda todo junto con «Guardar»: cancelar no deja nada a medias.

const pbReposCss = document.createElement('style');
pbReposCss.textContent = `
.modal:has(.pbrep){width:min(1100px,94vw)}
.modal:has(.pbrep) .mb{flex:1;min-height:0;overflow:hidden;padding:0;gap:0}
.pbrep{display:flex;flex-direction:column;flex:1;min-height:0}
.pbrep .jtabs{padding:0 16px}
.pbrep .jtabs small{color:var(--mute);font-weight:400}
.pbrep .head{display:flex;align-items:center;gap:14px;flex-wrap:wrap;padding:12px 16px 6px}
.pbrep .note{color:var(--mute);font-size:12px}
.pbrep .bar{display:flex;gap:14px;align-items:center;padding:6px 16px 10px;border-bottom:1px solid var(--line)}
.pbrep .bar input[type=search]{flex:1;max-width:360px}
.pbrep .bar .lk{border:0;background:none;padding:0;color:var(--accent);font:500 12.5px var(--sans);cursor:pointer}
.pbrep .bar .lk:hover{text-decoration:underline}
.pbrep .bar .cnt{margin-left:auto;color:var(--mute);font-size:12px;white-space:nowrap}
.pbrep .list{flex:1;min-height:0;overflow:auto;display:grid;grid-template-columns:repeat(auto-fill,minmax(250px,1fr));align-content:start;gap:0 18px;padding:10px 16px 14px}
.pbrep .list .row{display:flex;align-items:center;gap:8px;padding:4px 6px;border-radius:6px;cursor:pointer;font:13px var(--sans);min-width:0}
.pbrep .list .row:hover{background:var(--hover,rgba(255,255,255,.05))}
.pbrep .list .row .n{flex:1;min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.pbrep .list .row.off .n{color:var(--mute)}
.pbrep .list .row small{color:var(--mute);font-size:11px;white-space:nowrap}
.pbrep .list .msg{grid-column:1/-1;color:var(--mute);font-size:12.5px;padding:6px 0}
`;
document.head.append(pbReposCss);

const pbLow = s => s.toLowerCase();

async function pbReposDialog() {
  const hd = pbHidden();
  const owners = (pbSt.data?.owners || []).filter(o => !pbHas(hd.owners, o));
  if (!owners.length) { toast('No hay dueños visibles: prendé alguno en la fila de dueños'); return; }
  // Borrador: sets en minúscula para comparar, y el nombre como lo dio GitHub para guardar.
  const names = new Map();
  const keep = r => { names.set(pbLow(r), r); return pbLow(r); };
  const d = { only: new Set(hd.only.map(pbLow)), allow: new Set(hd.allow.map(keep)), repos: new Set(hd.repos.map(keep)) };
  const lists = {}; // dueño -> repos de GitHub, o { error }
  const open = (pbSt.data?.prs || []).reduce((m, p) => m.set(pbLow(p.repo), (m.get(pbLow(p.repo)) || 0) + 1), new Map());
  let cur = owners[0], q = '';

  const body = h('div', { class: 'pbrep' });
  const draw = () => {
    const only = d.only.has(pbLow(cur));
    const l = lists[cur];
    const own = h('div', { class: 'jtabs', role: 'tablist', 'aria-label': 'Dueño' }, owners.map(o => h('button', { role: 'tab', class: o === cur ? 'on' : '',
      'aria-selected': String(o === cur), onclick: () => { cur = o; q = ''; load(); draw(); } }, o, d.only.has(pbLow(o)) ? h('small', {}, 'solo tildados') : null)));
    const mode = h('div', { class: 'jseg', role: 'group', 'aria-label': 'Modo' }, [['all', 'Todos menos los ocultos'], ['only', 'Solo los tildados']].map(([m, t]) =>
      h('button', { class: (m === 'only') === only ? 'on' : '', 'aria-pressed': String((m === 'only') === only), onclick: () => setMode(m === 'only') }, t)));
    const note = h('span', { class: 'note' }, only
      ? 'Se ven solo los repos tildados. Un repo nuevo no aparece hasta que lo tildes.'
      : 'Se ve todo menos lo destildado. Un repo nuevo aparece solo.');
    const search = h('input', { type: 'search', placeholder: 'Buscar repo', value: q, spellcheck: 'false', 'aria-label': 'Buscar repo' });
    search.addEventListener('input', () => { q = search.value; drawList(); });
    const all = v => () => { for (const r of shown()) set(r, v); drawList(); };
    const cnt = h('span', { class: 'cnt' });
    const bar = h('div', { class: 'bar' }, search, h('button', { class: 'lk', onclick: all(true) }, 'Tildar todos'), h('button', { class: 'lk', onclick: all(false) }, 'Destildar todos'), cnt);
    const list = h('div', { class: 'list' });
    const drawList = () => {
      const rs = shown();
      const rows = rs.map(r => {
        const n = open.get(pbLow(r)) || 0, on = checked(r);
        const cb = h('input', { type: 'checkbox', checked: on, onchange: e => { set(r, e.target.checked); drawList(); } });
        return h('label', { class: 'row' + (on ? '' : ' off'), title: r }, cb, h('span', { class: 'n' }, r.split('/')[1]), n ? h('small', {}, `${n} PR${n === 1 ? '' : 's'}`) : null);
      });
      cnt.textContent = l && !l.error ? `${rs.filter(checked).length} de ${rs.length} se ven` : '';
      list.replaceChildren(...(l == null ? [h('div', { class: 'msg' }, 'Cargando repos…')]
        : l.error ? [h('div', { class: 'msg', style: { color: 'var(--bad)' } }, '⚠ ' + l.error)]
        : rows.length ? rows : [h('div', { class: 'msg' }, 'Ningún repo coincide.')]));
    };
    drawList();
    body.replaceChildren(own, h('div', { class: 'head' }, mode, note), bar, list);
  };
  // Los repos del dueño: los de GitHub más los que ya figuran en los ajustes (un repo archivado o fuera de los 500 igual se
  // puede destildar), los activos primero.
  const shown = () => {
    const l = lists[cur];
    if (!l || l.error) return [];
    const base = l.map(r => r.name);
    const extra = [...names.values()].filter(r => pbLow(r.split('/')[0]) === pbLow(cur) && !base.some(b => pbLow(b) === pbLow(r)));
    const t = pbLow(q.trim());
    return [...base, ...extra].filter(r => !t || pbLow(r).includes(t));
  };
  const checked = r => d.only.has(pbLow(cur)) ? d.allow.has(pbLow(r)) : !d.repos.has(pbLow(r));
  const set = (r, v) => {
    const k = keep(r);
    if (d.only.has(pbLow(cur))) v ? d.allow.add(k) : d.allow.delete(k);
    else v ? d.repos.delete(k) : d.repos.add(k);
  };
  // Pasar a «solo los tildados» arranca con los repos que hoy tienen PRs abiertos y no están ocultos, así la bandeja no
  // queda vacía de golpe. Volver a «todos menos los ocultos» deja los ocultos como estaban.
  const setMode = only => {
    const o = pbLow(cur);
    if (only === d.only.has(o)) return;
    if (only) {
      d.only.add(o);
      const mine = [...d.allow].some(k => k.startsWith(o + '/'));
      if (!mine) for (const p of pbSt.data?.prs || []) if (pbLow(p.owner) === o && !d.repos.has(pbLow(p.repo))) d.allow.add(keep(p.repo));
    } else d.only.delete(o);
    draw();
  };
  const load = async () => {
    if (lists[cur]) return;
    const o = cur;
    try { lists[o] = (await api('GET', `/api/prs/repos?owner=${encodeURIComponent(o)}`)).repos || []; } catch (e) { lists[o] = { error: String(e.message || e) }; }
    if (o === cur) draw();
  };
  load();
  draw();
  const ok = await modal('Repos que se ven en la bandeja', [body], 'Guardar', () => true);
  if (!ok) return;
  const out = set => [...set].map(k => names.get(k) || k);
  await pbSaveHidden({ owners: hd.owners, repos: out(d.repos), allow: out(d.allow), only: owners.filter(o => d.only.has(pbLow(o))).concat(hd.only.filter(o => !owners.some(x => pbLow(x) === pbLow(o)))) });
}
