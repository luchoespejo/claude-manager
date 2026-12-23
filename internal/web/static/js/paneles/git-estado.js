'use strict';
// ------------------------------------------------------------------ estado de git compartido (rama y archivos)
// Una sola consulta a /git alimenta la rama de la cabecera y las marcas del panel de archivos. Se guarda por sesión para
// no repetir el pedido cada vez que se repinta, y se invalida por tiempo (ver el temporizador de abajo).
const GS = new Map(); // sesión -> { at, repo, branch, detached, root, files }
async function gitSnap(s, maxAge = 0) {
  const c = GS.get(s.id);
  if (c && Date.now() - c.at < maxAge) return c;
  let g;
  try { g = await gitApi(s, ''); } catch { g = { repo: false }; }
  const snap = { at: Date.now(), repo: !!g.repo, branch: g.branch || '', detached: !!g.detached, root: g.root || '', files: g.files || [] };
  GS.set(s.id, snap);
  paintBranch(s.id, snap);
  return snap;
}

// Rama junto al nombre de la sesión: antes solo se veía entrando a la pestaña de Git.
function branchChip(s) {
  // Clase brch y no br: .br ya es el indicador de actividad (arbol.css) y le pasaba su alto y su svg absoluto al chip.
  const el = h('button', { class: 'brch', type: 'button', 'data-br': s.id, title: 'Rama de git de esta carpeta (clic: abrir cambios)', onclick: e => { e.stopPropagation(); select(s.id); setRtab('git'); } });
  const c = GS.get(s.id);
  if (c) fillBranch(el, c);
  if (!c || Date.now() - c.at > 15000) gitSnap(s);
  return el;
}
function fillBranch(el, g) {
  const name = g.detached ? 'HEAD suelto' : g.branch;
  el.replaceChildren(...(g.repo && g.branch ? [icon(ICONS.git), h('span', {}, name)] : []));
  el.setAttribute('aria-label', g.repo && g.branch ? `Rama ${name}: abrir los cambios` : 'Rama de git');
  el.classList.toggle('det', !!g.detached);
}
function paintBranch(sid, g) { document.querySelectorAll(`[data-br="${sid}"]`).forEach(el => fillBranch(el, g)); }
