'use strict';
// ------------------------------------------------------------------ visor (diff, archivo, commit)
function viewer(title, content, actions = []) {
  const close = () => veil.remove();
  const veil = h('div', { class: 'veil' },
    h('div', { class: 'modal wide' }, h('div', { class: 'mh' }, h('span', { class: 'grow' }, title), ...actions.map(([t, ic, fn]) => ib(t, ic, fn)), h('button', { class: 'ib', onclick: close, title: 'Cerrar (Esc)' }, '✕')), content));
  veil._cancel = close;
  closeOnBackdrop(veil, close);
  document.body.append(veil);
}
function diffPre(text) {
  const pre = h('pre', { class: 'code' });
  pre.append(...text.split('\n').map(l => h('span', { class: l.startsWith('+') && !l.startsWith('+++') ? 'a' : l.startsWith('-') && !l.startsWith('---') ? 'd' : l.startsWith('@@') ? 'h' : /^(diff|index|commit|Author|Date|---|\+\+\+)/.test(l) ? 'm' : '' }, l + '\n')));
  return pre;
}
