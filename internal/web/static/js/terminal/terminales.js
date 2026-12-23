'use strict';
// ------------------------------------------------------------------ terminales
// Cada terminal se crea una vez y queda viva aunque no se vea: cambiar de sesión es mover un
// elemento del DOM, sin reconectar ni repetir la salida. WebGL se carga solo en las visibles
// (Chromium tiene un límite de ~16 contextos WebGL por página).
const T = new Map();

// <sel-teclado>
// Selección con el teclado: Shift+flechas extiende la selección desde el cursor (como en un editor), Shift+Home/End hasta
// el borde de la línea y Ctrl+Shift+←/→ de a palabra. xterm.js no la trae y esas teclas le llegaban a claude, así que para
// seleccionar mucho había que arrastrar el mouse y esperar que la terminal fuera corriendo sola. Devuelve true si la
// tecla se usó para seleccionar (y no tiene que ir a la terminal). Ctrl+Shift+↑/↓ siguen siendo de la app.
function keySelect(term, e) {
  const nav = ['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown', 'Home', 'End'];
  if (!nav.includes(e.code) || !e.shiftKey || e.altKey || e.metaKey) return false;
  if (e.ctrlKey && !['ArrowLeft', 'ArrowRight'].includes(e.code)) return false;
  const b = term.buffer.active, cols = term.cols, last = b.length - 1;
  const text = y => b.getLine(y)?.translateToString(true) || '';
  // Si la selección actual no es la que armó esta función (la persona la cambió con el mouse), se arranca de nuevo
  // desde el cursor de la terminal.
  const k = term._ks;
  const mine = k && term.hasSelection() && term.getSelection() === k.text;
  const st = mine ? k : { ax: b.cursorX, ay: b.baseY + b.cursorY, hx: b.cursorX, hy: b.baseY + b.cursorY };
  let { hx, hy } = st;
  const word = e.ctrlKey;
  if (e.code === 'ArrowLeft') {
    if (word) {
      const t = text(hy);
      let i = hx; while (i > 0 && /\s/.test(t[i - 1] || ' ')) i--; while (i > 0 && !/\s/.test(t[i - 1])) i--;
      if (i === hx && hy > 0) { hy--; hx = text(hy).length; } else hx = i;
    } else if (hx > 0) hx--; else if (hy > 0) { hy--; hx = cols - 1; }
  } else if (e.code === 'ArrowRight') {
    if (word) {
      const t = text(hy);
      let i = hx; while (i < t.length && !/\s/.test(t[i])) i++; while (i < t.length && /\s/.test(t[i])) i++;
      if (i === hx && hy < last) { hy++; hx = 0; } else hx = i;
    } else if (hx < cols - 1) hx++; else if (hy < last) { hy++; hx = 0; }
  } else if (e.code === 'ArrowUp') hy = Math.max(0, hy - 1);
  else if (e.code === 'ArrowDown') hy = Math.min(last, hy + 1);
  else if (e.code === 'Home') hx = 0;
  else if (e.code === 'End') hx = text(hy).length;
  const a = { x: st.ax, y: st.ay }, h = { x: hx, y: hy };
  const [s0, s1] = (a.y < h.y || (a.y === h.y && a.x <= h.x)) ? [a, h] : [h, a];
  const len = (s1.y - s0.y) * cols + (s1.x - s0.x);
  if (len <= 0) { term.clearSelection(); term._ks = null; return true; }
  term.select(s0.x, s0.y, len);
  term._ks = { ax: st.ax, ay: st.ay, hx, hy, text: term.getSelection() };
  // Que el extremo que se mueve no salga de la vista; si ya se ve, no se toca el scroll.
  if (hy < b.viewportY) term.scrollToLine(hy);
  else if (hy >= b.viewportY + term.rows) term.scrollToLine(hy - term.rows + 1);
  return true;
}
// </sel-teclado>

function ensureTerm(s) {
  if (T.has(s.id)) return T.get(s.id);
  const el = h('div', { class: 'term' });
  // Los links que claude dibuja como hipervínculo (OSC 8) no pasan por linkProvider: los abre xterm con un confirm() y un
  // window.open() en blanco que después redirige. La ventana de la app bloquea esa ventana en blanco (no es una URL externa),
  // así que el link no abría nada. Se mandan por openUrl, el mismo camino que «Abrir en el navegador».
  const linkHandler = { activate: (_e, uri) => openUrl(uri) };
  const term = new Terminal({ ...termOptions(), allowProposedApi: true, linkHandler });
  const fit = new FitAddon.FitAddon();
  term.loadAddon(fit);
  term.registerLinkProvider(linkProvider(term, s.id));
  term.open(el);
  const t = { id: s.id, el, term, fit, ws: null, webgl: null, cols: 0, rows: 0 };
  // Atajos de la app que la terminal tiene que dejar pasar; el resto va a claude.
  term.attachCustomKeyEventHandler(e => {
    if (e.type !== 'keydown') return true;
    if (keySelect(term, e)) { e.preventDefault(); return false; }
    // Ctrl+C con texto seleccionado copia; sin selección sigue siendo la interrupción de claude.
    if (e.ctrlKey && !e.shiftKey && !e.altKey && !e.metaKey && e.code === 'KeyC' && term.hasSelection()) { navigator.clipboard.writeText(cleanSelection(term.getSelection())).catch(() => {}); term.clearSelection(); return false; }
    if (e.ctrlKey && e.shiftKey && e.code === 'KeyC') { if (term.hasSelection()) navigator.clipboard.writeText(cleanSelection(term.getSelection())); return false; }
    if (e.ctrlKey && e.shiftKey && ['KeyN', 'KeyB', 'KeyE', 'KeyK', 'KeyF', 'KeyP', 'ArrowUp', 'ArrowDown'].includes(e.code)) return false;
    if (e.ctrlKey && (e.code === 'PageUp' || e.code === 'PageDown')) return false;
    // Shift+Enter = salto de línea en el mensaje. xterm manda el mismo \r que Enter y claude lo envía;
    // ESC + CR (lo que manda Alt+Enter) es lo que claude toma como "nueva línea".
    if (e.key === 'Enter' && e.shiftKey && !e.ctrlKey && !e.altKey && !e.metaKey) {
      e.preventDefault();
      if (t.ws?.readyState === 1) t.ws.send(JSON.stringify({ t: 'i', d: '\x1b\r' }));
      return false;
    }
    return true;
  });
  el.addEventListener('wheel', () => resyncScroll(t), { capture: true, passive: true });
  // Solo se retiene la salida cuando el arrastre lo resuelve xterm. Si claude pidió el mouse (mouseTrackingMode distinto
  // de 'none') la selección la dibuja claude con su propia salida: retenerla deja el resaltado sin mostrarse hasta soltar.
  el.addEventListener('mousedown', e => { if (e.button === 0 && term.modes.mouseTrackingMode === 'none') t.hold = true; }, { capture: true });
  term.onData(d => t.ws?.readyState === 1 && t.ws.send(JSON.stringify({ t: 'i', d })));
  el.addEventListener('contextmenu', e => { e.preventDefault(); const cur = sessionById(s.id); if (cur) menu(e, termMenu(cur, t)); });
  // Imagen pegada: el navegador no puede meterla en la terminal. Se guarda en la PC y se escribe la ruta;
  // claude la adjunta solo. En captura para que xterm no la trate también como texto.
  el.addEventListener('paste', e => {
    const img = [...(e.clipboardData?.items || [])].find(i => i.kind === 'file' && i.type.startsWith('image/'))?.getAsFile();
    if (img) { e.preventDefault(); e.stopPropagation(); pasteImage(s.id, term, img); return; }
    if (looksBinary(e.clipboardData?.getData('text/plain') || '')) { e.preventDefault(); e.stopPropagation(); toast(BINARY_PASTE); }
  }, true);
  // Archivos soltados: como en una terminal común, se escribe la ruta y claude los adjunta solo. Sin esto Chromium intenta
  // abrir el archivo como página, la ventana lo frena y no pasa nada.
  el.addEventListener('dragover', e => { if (hasFiles(e)) { e.preventDefault(); e.dataTransfer.dropEffect = 'copy'; } }, true);
  el.addEventListener('drop', e => {
    if (!hasFiles(e)) return;
    e.preventDefault(); e.stopPropagation();
    dropFiles(s.id, term, [...e.dataTransfer.files]);
  }, true);
  el.addEventListener('mousedown', () => { if (S.sel !== s.id) { S.sel = s.id; pref.set('sel', s.id); renderTop(); renderTabsOnly(); renderTree(); renderRight(); markFocus(); } });
  new ResizeObserver(() => fitTerm(t)).observe(el);
  T.set(s.id, t);
  connectTerm(t);
  return t;
}

async function pasteImage(sid, term, img) {
  try {
    const r = await fetch(`/api/sessions/${sid}/image`, { method: 'POST', headers: { 'Content-Type': img.type }, body: img });
    if (!r.ok) throw new Error((await r.text()).trim() || r.statusText);
    term.paste((await r.json()).path + ' '); term.focus();
  } catch (err) { fail(err); }
}
const hasFiles = e => [...(e.dataTransfer?.types || [])].includes('Files');

// Un navegador no dice la ruta real (cmEscritorio existe solo si algo que envuelve a la página la ofrece): una imagen se
// guarda en la PC como al pegarla y cualquier otro archivo se avisa, porque subirlo abriría una puerta que hoy no existe.
async function dropFiles(sid, term, files) {
  const paths = [], skipped = [];
  for (const f of files) {
    const p = window.cmEscritorio?.rutaDe(f) || '';
    if (p) paths.push(shellQuote(p));
    else if (f.type.startsWith('image/')) await pasteImage(sid, term, f);
    else skipped.push(f.name);
  }
  if (paths.length) { term.paste(paths.join(' ') + ' '); term.focus(); }
  if (skipped.length) toast(`No se pudo adjuntar ${skipped.join(', ')}: soltar archivos que no son imágenes necesita la ventana de escritorio`, 'var(--bad)');
}

// Una ruta con espacios o comillas va entre comillas simples, como la deja una terminal al soltar un archivo.
const shellQuote = p => /^[\w@%+=:,./~-]+$/.test(p) ? p : `'${p.replaceAll("'", `'\\''`)}'`;

// Algunas herramientas de captura dejan la imagen y además una versión «texto» con los bytes del PNG.
// Pegada en la terminal, le llega a claude como un mensaje de basura binaria. Se reconoce por la firma del
// PNG, por bytes nulos o porque casi todo son caracteres que no se pudieron decodificar.
const BINARY_PASTE = 'El portapapeles tiene datos binarios, no texto: no se pegó';
function looksBinary(text) {
  if (!text) return false;
  if (/^\uFFFD?PNG\r?\n/.test(text) || text.includes('\0')) return true;
  const bad = text.length > 64 ? (text.match(/\uFFFD/g) || []).length : 0;
  return bad > text.length / 20;
}
// «Pegar» del menú: lee el portapapeles a mano, así que tiene que hacer lo mismo que Ctrl+Shift+V.
// Una imagen se guarda y se escribe su ruta; el texto binario no se pega.
async function pasteClipboard(sid, term) {
  try {
    for (const it of await navigator.clipboard.read()) {
      const type = it.types.find(x => x.startsWith('image/'));
      if (type) return pasteImage(sid, term, await it.getType(type));
    }
  } catch {} // sin permiso para leer imágenes: queda el texto
  let text;
  try { text = await navigator.clipboard.readText(); } catch (err) { return fail(err); }
  if (looksBinary(text)) return toast(BINARY_PASTE);
  term.paste(text);
}
