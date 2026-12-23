'use strict';
// ------------------------------------------------------------------ diálogos
// opts.danger pinta el botón de confirmar en rojo: una acción que no se puede deshacer no debe verse igual que «Aceptar».
function modal(title, bodyEls, okLabel, onOk, opts = {}) {
  return new Promise(resolve => {
    // Al cerrar, el foco vuelve a lo que lo tenía: con teclado, si no, se pierde y hay que recorrer todo desde el principio.
    const back = document.activeElement;
    const done = v => { veil.remove(); back?.isConnected && back.focus?.(); resolve(v); };
    const ok = h('button', { class: opts.danger ? 'primary bad' : 'primary' }, okLabel);
    const tid = 'mh' + Math.random().toString(36).slice(2, 8);
    // Clic afuera cierra solo si no se tocó nada: perder un formulario a medio llenar por un clic de más no se deshace.
    let dirty = false;
    const veil = h('div', { class: 'veil', oninput: () => { dirty = true; }, onchange: () => { dirty = true; } },
      h('div', { class: 'modal', role: 'dialog', 'aria-modal': 'true', 'aria-labelledby': tid }, h('div', { class: 'mh', id: tid }, title), h('div', { class: 'mb' }, bodyEls),
        h('div', { class: 'mf' }, h('button', { class: 'btn', onclick: () => done(null) }, 'Cancelar'), ok)));
    veil._cancel = () => done(null);
    closeOnBackdrop(veil, () => { if (!dirty) done(null); });
    ok.addEventListener('click', async () => { const v = await onOk(); if (v !== undefined) done(v); });
    veil.addEventListener('keydown', e => { // Enter confirma desde un campo de texto; en un selector o un botón hace lo suyo (abrir, pulsar), no crear.
      if (e.key === 'Enter' && e.target.tagName === 'INPUT' && !['checkbox', 'radio', 'button', 'range'].includes(e.target.type)) { e.preventDefault(); ok.click(); } });
    document.body.append(veil);
    // En una confirmación sin campos el foco va a «Cancelar»: Enter no tiene que borrar nada por reflejo.
    requestAnimationFrame(() => (veil.querySelector('input,select,textarea') || (opts.danger ? veil.querySelector('.mf .btn') : ok))?.focus());
  });
}
function ask(title, value = '', placeholder = '') {
  const inp = h('input', { value, placeholder });
  setTimeout(() => inp.select(), 20);
  return modal(title, [inp], 'Aceptar', () => inp.value.trim() || null);
}
// Cada confirmación dice qué hace el botón («Descartar», «Quitar»…) en vez de un «Sí» que obliga a releer la pregunta.
function confirmBox(text, okLabel = 'Aceptar', opts = {}) { return modal(opts.title || 'Confirmar', [h('div', { style: { whiteSpace: 'pre-line' } }, text)], okLabel, () => true, opts); }
