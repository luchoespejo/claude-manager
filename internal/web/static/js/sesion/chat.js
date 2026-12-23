// Modo chat de una sesión de Claude (como el de Orca): en vez de la terminal, una vista de conversación. Es la misma
// conversación: al cambiar de modo el servidor corta un claude y el otro la retoma con --resume (ver internal/app/chat_http.go).
// La vista es una isla React (web/chat, compilada a /static/chat): se baja recién al abrir el primer chat, así quien usa solo la
// terminal no la carga nunca. Este archivo es el pegamento: el selector Terminal | Chat, el contenedor y los datos del pie.
// Usa h, S, api, toast, fail, profile, refresh y select de los otros scripts: se resuelven al llamar.

const chatCss = document.createElement('style');
chatCss.textContent = `
.modeseg{display:inline-flex;border:1px solid var(--line);border-radius:7px;overflow:hidden;flex:none}
.modeseg button{height:24px;padding:0 10px;border:0;background:none;color:var(--mute);font:600 11.5px var(--sans);cursor:pointer}
.modeseg button+button{border-left:1px solid var(--line)}
.modeseg button.on{background:var(--sel);color:var(--fg)}
.modeseg button:disabled{cursor:default;opacity:.6}
.chatbox{flex:1;min-height:0;display:flex;flex-direction:column}
.chatbox>.chatwait{margin:auto;color:var(--mute);font:13px var(--sans)}
.pane.chatsh>.term{flex:none;height:var(--shellh,220px)}
.shgrip{height:5px;flex:none;cursor:row-resize;background:var(--line)}
.shgrip:hover,.shgrip.drag{background:var(--accent)}
`;
document.head.append(chatCss);

const CHATS = new Map(); // sid → contenedor del chat (se reusa entre repintados: React y su WebSocket siguen vivos)
let chatMod = null;      // promesa del módulo de la isla

function chatModule() {
  if (!chatMod) {
    document.head.append(h('link', { rel: 'stylesheet', href: '/static/chat/chat.css' }));
    chatMod = import('/static/chat/chat.js').catch(e => { chatMod = null; throw e; });
  }
  return chatMod;
}

// chatInfo: lo que muestra el pie del chat. modelo y esfuerzo son los elegidos para la sesión ("" = los de la cuenta) y
// modeloActual el que informa claude: con eso los chips muestran qué corre de verdad cuando no se eligió ninguno.
function chatInfo(s) {
  const p = profile(s.profile);
  return { cwd: s.cwd, rama: s.git?.branch || '', cuenta: p.label || p.name, cuentaId: p.name, color: p.color,
    modelo: s.model || '', modeloActual: s.status?.model || '', esfuerzo: s.effort || '',
    permisos: s.skipPermissions ? 'bypassPermissions' : (s.permMode || '') };
}

// Terminal debajo del chat. En modo chat la terminal queda en el shell de la carpeta (claude corre aparte): se puede mostrar
// debajo de la conversación para correr comandos sin salir del chat. Es por sesión y no se recuerda entre recargas: la mayoría
// de las veces no hace falta.
const CHAT_SHELL = new Set();
ICONS.term = '<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M7 9l3 3-3 3M12 15h5"/>';

function shellToggle(s) {
  const on = CHAT_SHELL.has(s.id);
  const b = ib(on ? 'Ocultar la terminal de la carpeta' : 'Mostrar la terminal de la carpeta debajo del chat', 'term', () => {
    if (on) CHAT_SHELL.delete(s.id); else CHAT_SHELL.add(s.id);
    renderStage();
    if (!on) requestAnimationFrame(() => T.get(s.id)?.term.focus());
  });
  b.setAttribute('aria-pressed', String(on));
  if (on) b.classList.add('on');
  return b;
}

// shellGrip: la barra para cambiar el alto de la terminal (se recuerda). La terminal se reajusta sola (ResizeObserver).
function shellGrip(pane) {
  pane.style.setProperty('--shellh', pref.get('chatshellh', 220) + 'px');
  const grip = h('div', { class: 'shgrip', role: 'separator', 'aria-orientation': 'horizontal', title: 'Arrastrá para cambiar el alto de la terminal' });
  grip.addEventListener('mousedown', e => {
    e.preventDefault();
    const term = pane.querySelector(':scope > .term');
    const startY = e.clientY, start = term.offsetHeight;
    grip.classList.add('drag');
    const move = ev => {
      const v = Math.max(90, Math.min(pane.clientHeight - 200, start + (startY - ev.clientY)));
      pane.style.setProperty('--shellh', v + 'px');
      pref.set('chatshellh', Math.round(v));
    };
    const up = () => { grip.classList.remove('drag'); removeEventListener('mousemove', move); removeEventListener('mouseup', up); };
    addEventListener('mousemove', move); addEventListener('mouseup', up);
  });
  return grip;
}

// chatPane devuelve el contenedor del chat de la sesión, montando la isla la primera vez.
function chatPane(s) {
  let el = CHATS.get(s.id);
  if (!el) {
    el = h('div', { class: 'chatbox', 'data-chat': s.id }, h('p', { class: 'chatwait' }, 'Cargando el chat…'));
    CHATS.set(s.id, el);
    chatModule().then(m => { el.replaceChildren(); m.mount(el, s.id, chatInfo(sessionById(s.id) || s)); })
      .catch(e => { el.replaceChildren(h('p', { class: 'chatwait' }, 'No se pudo cargar el chat: ' + e.message)); });
  }
  return el;
}

// chatRefresh: con cada aviso del servidor se actualiza el pie de los chats abiertos y se sueltan los que ya no corresponden
// (sesión cerrada o vuelta a la terminal).
function chatRefresh() {
  for (const [sid, el] of CHATS) {
    const s = sessionById(sid);
    if (s?.mode === 'chat') { chatMod?.then(m => el.isConnected && m.mount(el, sid, chatInfo(s))); continue; }
    chatMod?.then(m => m.unmount(el));
    el.remove();
    CHATS.delete(sid);
    CHAT_SHELL.delete(sid);
  }
}

// modeSeg: el selector Terminal | Chat de la cabecera de una sesión de Claude.
function modeSeg(s) {
  const cur = s.mode === 'chat' ? 'chat' : 'terminal';
  const box = h('span', { class: 'modeseg', role: 'group', 'aria-label': 'Modo de la sesión', onclick: e => e.stopPropagation() });
  const pick = async mode => {
    if (mode === cur) return;
    box.querySelectorAll('button').forEach(b => { b.disabled = true; });
    try {
      await api('POST', `/api/sessions/${s.id}/mode`, { mode });
      await refresh();
    } catch (e) { fail(e); box.querySelectorAll('button').forEach(b => { b.disabled = false; }); }
  };
  for (const [mode, label, tip] of [['terminal', 'Terminal', 'Claude en la terminal, como siempre'], ['chat', 'Chat', 'La misma conversación como chat: mensajes, herramientas y permisos en tarjetas']]) {
    box.append(h('button', { type: 'button', class: mode === cur ? 'on' : '', 'aria-pressed': String(mode === cur), title: tip, onclick: () => pick(mode) }, label));
  }
  return box;
}
