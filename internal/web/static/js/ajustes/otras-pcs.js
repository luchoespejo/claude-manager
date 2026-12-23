'use strict';
// ------------------------------------------------------------------ trabajar en otra PC
// Sección «Otras PCs» de Ajustes: abre una ventana con la interfaz completa del Claude Manager de OTRA máquina, por un túnel SSH
// que arma el servidor de esta (internal/remoto). La lista (nombre, destino SSH y carpeta runtime de la otra PC) se guarda en esta
// máquina; el token no: se lee de la otra PC en cada conexión. Vive en Ajustes y no en la barra superior porque se usa de a ratos y
// la barra ya tiene de sobra.
function otrasPCsPanel() {
  let pcs = [], open = [];
  const list = h('div', { class: 'st-stack' });
  const nm = h('input', { placeholder: 'Escritorio' }), dest = h('input', { placeholder: 'usuario@host (o un alias de ~/.ssh/config)', spellcheck: 'false' });
  const rt = h('input', { placeholder: '~/code/personal/github/claude-manager-v3/.runtime-8790', spellcheck: 'false' });
  const port = h('input', { placeholder: '8790', inputmode: 'numeric' });
  const load = async () => {
    try { const r = await api('GET', '/api/remotos'); pcs = r.pcs; open = r.open || []; } catch (e) { fail(e); }
    paint();
  };
  const save = async next => { try { const r = await api('PUT', '/api/remotos', next); pcs = r.pcs; open = r.open || []; paint(); dispatchEvent(new Event('cm:remotos')); return true; } catch (e) { fail(e); return false; } };
  const connect = async (pc, btn) => {
    btn.disabled = true; btn.textContent = 'Conectando…';
    try { await api('POST', `/api/remotos/${encodeURIComponent(pc.name)}/abrir`); toast('Ventana de ' + pc.name + ' abierta', 'var(--ok)'); await load(); }
    catch (e) { fail(e); btn.disabled = false; btn.textContent = 'Conectar'; }
  };
  const paint = () => {
    list.replaceChildren(...(pcs.length ? pcs.map(pc => {
      const go = h('button', { class: 'primary', type: 'button', disabled: open.includes(pc.name) ? true : null, onclick: () => connect(pc, go) }, open.includes(pc.name) ? 'Abierta' : 'Conectar');
      return h('div', { class: 'mrow' }, h('div', { class: 'mx' }, h('div', { class: 'm1' }, h('b', {}, pc.name)), h('div', { class: 'm2' }, pc.ssh + ' · puerto ' + pc.port + ' · ' + pc.runtime)),
        go, h('button', { class: 'ib', type: 'button', title: 'Quitar de la lista', onclick: async () => { if (await confirmBox(`¿Sacar «${pc.name}» de la lista? No toca esa PC.`, 'Quitar', { danger: true })) save(pcs.filter(p => p.name !== pc.name)); } }, '✕'));
    }) : [h('p', { class: 'st-hint' }, 'Todavía no agregaste ninguna PC. Completá los datos de abajo.')]));
  };
  const add = h('button', { class: 'primary', type: 'button', onclick: async () => {
    if (!nm.value.trim() && !dest.value.trim() && !rt.value.trim()) return; // nada para agregar
    const ok = await save([...pcs, { name: nm.value.trim(), ssh: dest.value.trim(), runtime: rt.value.trim(), port: +port.value || 0 }]);
    if (ok) nm.value = dest.value = rt.value = port.value = '';
  } }, 'Agregar');
  const field = (label, input) => h('div', { class: 'field' }, h('label', {}, label), input);
  paint(); load();
  return h('div', { class: 'st-stack' }, list,
    h('div', { class: 'osec' }, h('h4', {}, 'Agregar otra PC', h('small', {}, 'por SSH: la clave de esta máquina tiene que estar autorizada en la otra')),
      field('Nombre', nm), field('Destino SSH', dest), field('Carpeta de estado en esa PC (donde está el archivo token)', rt),
      field('Puerto del servidor en esa PC (opcional)', port), h('div', {}, add)));
}
