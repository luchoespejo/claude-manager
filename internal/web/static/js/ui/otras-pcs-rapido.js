'use strict';
// ------------------------------------------------------------------ acceso rápido a otra PC
// Botón al lado de «Buscar» para abrir el Claude Manager de otra máquina sin pasar por Ajustes → Otras PCs. Con una sola PC
// guardada lleva su nombre y conecta directo (el caso de todos los días: una notebook y un escritorio); con varias abre un menú
// para elegir. Sin PCs guardadas no se muestra: la lista se arma en Ajustes. Mientras la ventana de esa PC está abierta queda
// marcado y no vuelve a conectar (el servidor no deja abrir dos ventanas a la misma PC).

ICONS.pc = '<rect x="3" y="4" width="18" height="12" rx="2"/><path d="M8 20h8M12 16v4"/>';

let pcsRapido = { pcs: [], open: [] };

async function refrescarPCRapido() {
  try { pcsRapido = await api('GET', '/api/remotos'); pcsRapido.open ||= []; } catch { return; } // sin la lista no hay botón; no es un error para mostrar
  pintarPCRapido();
}

function pintarPCRapido() {
  const btn = $('#btnPC'), { pcs, open } = pcsRapido;
  btn.hidden = !pcs.length;
  if (!pcs.length) return;
  const una = pcs.length === 1 ? pcs[0] : null;
  const conectada = una ? open.includes(una.name) : open.length > 0;
  btn.classList.toggle('on', conectada);
  btn.replaceChildren(icon(ICONS.pc), h('span', {}, una ? una.name : 'Otras PCs'), conectada ? h('i', { class: 'pcr-punto', 'aria-hidden': 'true' }) : null);
  btn.title = una
    ? (conectada ? `${una.name}: ya tiene una ventana abierta` : `Abrir el Claude Manager de ${una.name} (por SSH)`)
    : 'Abrir el Claude Manager de otra PC (por SSH)';
  btn.setAttribute('aria-label', btn.title);
}

async function conectarPCRapido(pc) {
  if (pcsRapido.open.includes(pc.name)) return toast(`${pc.name} ya tiene una ventana abierta`);
  const btn = $('#btnPC');
  btn.disabled = true; btn.classList.add('cargando');
  toast(`Conectando a ${pc.name}…`);
  try { await api('POST', `/api/remotos/${encodeURIComponent(pc.name)}/abrir`); toast(`Ventana de ${pc.name} abierta`, 'var(--ok)'); }
  catch (e) { fail(e); }
  finally { btn.disabled = false; btn.classList.remove('cargando'); refrescarPCRapido(); }
}

$('#btnPC').onclick = e => {
  const { pcs, open } = pcsRapido;
  if (pcs.length === 1) return conectarPCRapido(pcs[0]);
  const r = e.currentTarget.getBoundingClientRect();
  closeMenus();
  buildMenu([{ header: 'Conectar a' }, ...pcs.map(pc => ({ label: pc.name + (open.includes(pc.name) ? ' · abierta' : ''), disabled: open.includes(pc.name), run: () => conectarPCRapido(pc) })),
    '-', { label: 'Administrar en Ajustes…', run: () => settingsDialog('pcs') }], r.left, r.bottom + 4);
};

// La lista cambia desde Ajustes o cuando se cierra la ventana de la otra PC: se vuelve a pedir al volver a esta ventana.
refrescarPCRapido();
addEventListener('focus', refrescarPCRapido);
addEventListener('cm:remotos', refrescarPCRapido);
