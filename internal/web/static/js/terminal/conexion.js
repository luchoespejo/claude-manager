'use strict';
// La salida de una terminal que no se ve (estacionada en #parking o todavía sin montar) no se parsea: se guarda y se
// vuelca de una vez al mostrarla. Con muchas sesiones imprimiendo a la vez, parsear todas en el hilo de la página lo
// satura y Chrome avisa «la aplicación no responde». Las que se ven se escriben una vez por cuadro, no por mensaje; las
// que se ven pero no tienen el foco (grilla) cada SLOW_MS, que es donde más se nota con varias sesiones imprimiendo.
// Mientras se arrastra el mouse para seleccionar no se escribe (hasta HOLD_MAX), para que la salida no corra la selección.
const PEND_MAX = 4 * 1024 * 1024;
const SLOW_MS = 150;
const HOLD_MAX = 2 * 1024 * 1024;
function termHidden(t) { return !t.el.isConnected || t.el.parentElement?.id === 'parking'; }
function termWrite(t, chunk) {
  if (t.stale) return;
  (t.q ||= []).push(chunk);
  t.qn = (t.qn || 0) + chunk.length;
  if (termHidden(t)) {
    // Si se acumula demasiado se descarta y se pide de nuevo al mostrarla: el servidor repite lo guardado.
    if (t.qn > PEND_MAX) { t.q = []; t.qn = 0; t.stale = true; }
    return;
  }
  if (t.hold && t.qn < HOLD_MAX) return;
  if (t.id === S.sel) {
    if (!t.raf) t.raf = requestAnimationFrame(() => { t.raf = 0; termFlush(t); });
  } else if (!t.slow) t.slow = setTimeout(() => { t.slow = 0; termFlush(t); }, SLOW_MS);
}
// Soltar el mouse (o perder el foco la ventana) termina la retención y vuelca lo acumulado.
function termRelease() { for (const t of T.values()) if (t.hold) { t.hold = false; termFlush(t); } }
addEventListener('mouseup', termRelease);
addEventListener('blur', termRelease);
function termFlush(t) {
  if (t.stale) { t.stale = false; t.ws?.close(); return; } // onclose reconecta y el servidor repite todo
  if (!t.q?.length) return;
  const q = t.q; t.q = []; t.qn = 0;
  if (q.length === 1) { t.term.write(q[0]); return; }
  const all = new Uint8Array(q.reduce((n, c) => n + c.length, 0));
  let o = 0;
  for (const c of q) { all.set(c, o); o += c.length; }
  t.term.write(all);
}

function connectTerm(t) {
  const ws = new WebSocket(`${location.protocol === 'https:' ? 'wss' : 'ws'}://${location.host}/ws/term/${t.id}`);
  ws.binaryType = 'arraybuffer';
  t.ws = ws;
  let first = true;
  ws.onmessage = ev => {
    if (typeof ev.data !== 'string') { termWrite(t, new Uint8Array(ev.data)); return; }
    const m = JSON.parse(ev.data);
    if (m.t !== 'size') return;
    if (first) {
      // (Re)conexión: el servidor repite la salida guardada. Se limpia antes y se dibuja con el
      // tamaño con el que se generó; después se ajusta al panel.
      first = false;
      t.q = []; t.qn = 0; t.stale = false;
      t.term.reset();
      t.term.resize(m.cols, m.rows);
      setTimeout(() => { t.cols = 0; fitTerm(t); }, 30);
    } else if (m.mine) {
      // Confirmación de lo que pidió esta ventana. Si no es lo último que pidió (se está arrastrando el borde), es un aviso viejo.
      if (m.cols === t.cols && m.rows === t.rows) { t.foreign = false; t.term.resize(m.cols, m.rows); }
    } else if (m.cols !== t.term.cols || m.rows !== t.term.rows) {
      t.foreign = true; // otra ventana cambió el tamaño: manda ella hasta que se use esta (ver termClaim)
      t.term.resize(m.cols, m.rows);
    }
  };
  ws.onclose = () => {
    if (t.ws !== ws) return;
    t.ws = null;
    if (T.has(t.id) && sessionById(t.id)) setTimeout(() => T.has(t.id) && !t.ws && connectTerm(t), 800);
  };
}

// Baja la terminal al final de verdad. term.scrollToBottom() no hace nada si el buffer ya cree estar abajo, y
// después de que la terminal estuvo estacionada (sin tamaño) la barra de scroll del DOM queda en 0 aunque lo que se
// ve sea lo último: al mover la rueda salta a esa posición. Se fija el scroll del DOM a mano.
function snapBottom(t) {
  if (!t) return;
  t.term.scrollToBottom();
  const vp = t.el.querySelector('.xterm-viewport');
  if (vp && vp.scrollTop < vp.scrollHeight - vp.clientHeight - 1) vp.scrollTop = vp.scrollHeight;
}

// Si la barra de scroll del DOM no coincide con lo que la terminal está mostrando (pasa después de estacionarla),
// el primer movimiento de rueda salta a la posición de la barra. Se la reacomoda justo antes de que la rueda actúe.
function resyncScroll(t) {
  const vp = t.el.querySelector('.xterm-viewport'), b = t.term.buffer.active;
  if (!vp || !b.length) return;
  const rowH = vp.scrollHeight / b.length, want = Math.round(b.viewportY * rowH);
  if (Math.abs(vp.scrollTop - want) > rowH * 1.5) vp.scrollTop = want;
}

// Una terminal tiene un solo tamaño aunque la muestren dos ventanas (esta PC y la notebook). Si cada una reenviara el suyo por
// su cuenta se pisarían sin fin: cada cambio hace que claude redibuje toda la pantalla y se ve como un parpadeo. Por eso, cuando
// otra ventana fija el tamaño, esta cede (t.foreign) y recién lo reclama cuando alguien la usa. No alcanza con mirar el foco:
// en dos máquinas las dos ventanas pueden tenerlo a la vez.
function termClaim(t) {
  if (!t.foreign || termHidden(t)) return;
  t.foreign = false;
  t.cols = 0; // obliga a mandar el tamaño aunque el panel no haya cambiado
  fitTerm(t);
}
// En captura, para reclamar antes de que actúe lo que se tocó (un botón que cambia los paneles, el modo foco).
for (const ev of ['keydown', 'pointerdown']) addEventListener(ev, () => T.forEach(termClaim), true);
addEventListener('focus', () => T.forEach(termClaim));

function fitTerm(t) {
  if (t.foreign) return;
  if (!t.el.isConnected || !t.el.offsetWidth || t.el.closest('#parking')) return;
  try { t.fit.fit(); } catch { return; }
  const { cols, rows } = t.term;
  if (cols !== t.cols || rows !== t.rows) {
    t.cols = cols; t.rows = rows;
    if (t.ws?.readyState === 1) t.ws.send(JSON.stringify({ t: 'r', cols, rows }));
  }
}

function setWebgl(t, on) {
  if (on && S.settings.noWebgl) return;
  if (on && !t.webgl) {
    try {
      const gl = new WebglAddon.WebglAddon();
      gl.onContextLoss(() => { gl.dispose(); t.webgl = null; });
      t.term.loadAddon(gl);
      t.webgl = gl;
    } catch { t.webgl = null; }
  } else if (!on && t.webgl) { t.webgl.dispose(); t.webgl = null; }
}

function dropTerm(id) {
  const t = T.get(id);
  if (!t) return;
  T.delete(id);
  const ws = t.ws; t.ws = null; ws?.close();
  setWebgl(t, false);
  t.term.dispose();
  t.el.remove();
}
