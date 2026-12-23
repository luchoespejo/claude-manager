// Dictado en la PC: un botón de micrófono en la barra de arriba (o Ctrl+Shift+M) graba, el servidor transcribe con lo elegido en
// Ajustes › Voz (Groq o el modelo local) y el texto se muestra para revisarlo antes de escribirlo en la terminal de la sesión
// elegida. No manda Enter: lo que se dicta queda escrito para corregir o mandar a mano. Igual que Orca, que confirma antes de
// insertar en una terminal: una transcripción equivocada no tiene que llegar sola a claude.
// Usa h, S, api, toast, fail, modal, icon, sessionById, sName y T de los otros scripts: se resuelven al llamar.

const dictCss = document.createElement('style');
dictCss.textContent = `
.ib.dict.rec{color:#fff;background:var(--bad)}
.ib.dict.busy{color:var(--accent)}
.ib.dict.rec svg{animation:dictp 1.2s ease-in-out infinite}
@keyframes dictp{50%{opacity:.45}}
@media (prefers-reduced-motion:reduce){.ib.dict.rec svg{animation:none}}
.dictbox{display:flex;flex-direction:column;gap:8px}
.dictbox textarea{width:100%;box-sizing:border-box;min-height:120px;resize:vertical;font:14px/1.5 var(--sans)}
.dictbox small{color:var(--mute);font:12px var(--sans)}
`;
document.head.append(dictCss);

const ICONO_MIC = '<rect x="9" y="3" width="6" height="11" rx="3"/><path d="M5 11a7 7 0 0 0 14 0M12 18v3"/>';
const dict = { rec: null, stream: null, chunks: [], sid: null, busy: false, btn: null };

function dictButton() {
  if (!dict.btn) {
    dict.btn = h('button', { class: 'ib dict', onclick: dictToggle }, icon(ICONO_MIC));
  }
  dictPaint();
  return dict.btn;
}

function dictPaint() {
  const b = dict.btn;
  if (!b) return;
  const label = dict.rec ? 'Terminar de dictar (Ctrl+Shift+M)' : dict.busy ? 'Transcribiendo…' : 'Dictar en la sesión (Ctrl+Shift+M)';
  b.classList.toggle('rec', !!dict.rec);
  b.classList.toggle('busy', dict.busy);
  b.title = label;
  b.setAttribute('aria-label', label);
  b.setAttribute('aria-pressed', String(!!dict.rec));
}

async function dictToggle() {
  if (dict.busy) return;
  if (dict.rec) { dict.rec.stop(); return; }
  const s = sessionById(S.sel);
  if (!s) { toast('Elegí una sesión para dictarle', 'var(--warn)'); return; }
  try {
    dict.stream = await navigator.mediaDevices.getUserMedia({ audio: true });
  } catch (e) { fail(new Error('No hay acceso al micrófono: ' + (e.message || e))); return; }
  dict.sid = s.id;
  dict.chunks = [];
  dict.rec = new MediaRecorder(dict.stream);
  dict.rec.ondataavailable = e => { if (e.data.size) dict.chunks.push(e.data); };
  dict.rec.onstop = dictFinish;
  dict.rec.start();
  api('POST', '/api/transcribe/warm').catch(() => {}); // el modelo local carga mientras hablás
  dictPaint();
}

async function dictFinish() {
  const type = dict.rec?.mimeType || 'audio/webm';
  dict.stream?.getTracks().forEach(t => t.stop());
  dict.rec = null; dict.stream = null;
  const blob = new Blob(dict.chunks, { type });
  dict.chunks = [];
  if (!blob.size) { dictPaint(); return; }
  dict.busy = true; dictPaint();
  let text = '';
  try {
    const r = await fetch('/api/transcribe', { method: 'POST', headers: { 'Content-Type': type }, body: blob });
    if (!r.ok) throw new Error((await r.text()).trim() || r.statusText);
    text = ((await r.json()).text || '').trim();
  } catch (e) { fail(e); }
  dict.busy = false; dictPaint();
  if (!text) { if (!document.querySelector('.toast')) toast('No se entendió nada', 'var(--warn)'); return; }
  const s = sessionById(dict.sid);
  if (!s) return;
  const area = h('textarea', { spellcheck: 'true', 'aria-label': 'Texto dictado' }, text);
  const chat = s.mode === 'chat';
  const ok = await modal(`Dictado para ${sName(s)}`, [h('div', { class: 'dictbox' }, area,
    h('small', {}, chat ? 'Se manda como mensaje al chat de la sesión.' : 'Se escribe en la terminal sin Enter: lo mandás vos.'))],
    chat ? 'Mandar al chat' : 'Escribir en la terminal', () => area.value);
  if (!ok) return;
  if (chat) { // en modo chat no hay claude en la terminal: el texto revisado va como mensaje
    try { await api('POST', `/api/sessions/${s.id}/convo/send`, { text: ok }); } catch (e) { fail(e); }
    return;
  }
  const t = T.get(s.id);
  if (!t) { toast('La terminal de la sesión no está abierta', 'var(--warn)'); return; }
  t.term.paste(ok);
  t.term.focus();
}

addEventListener('keydown', e => {
  if (e.ctrlKey && e.shiftKey && e.code === 'KeyM') { e.preventDefault(); dictToggle(); }
});
