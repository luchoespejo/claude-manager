// Ajustes › Voz: con qué se transcribe el dictado (Groq o un modelo Whisper en esta PC), en qué idioma, la key de Groq y los
// modelos locales, que se descargan desde acá como en Orca. La configuración va con el resto de los ajustes (saveSettings);
// los modelos y la key tienen sus rutas (/api/voz). La key nunca vuelve a la pantalla: el servidor solo dice si hay una.
// Usa h, S, api, toast, fail, confirmBox, saveSettings, stGroup, stRow, stSeg, stSelect y stSwitch: se resuelven al llamar.

const vozCss = document.createElement('style');
vozCss.textContent = `
.vz-models{display:flex;flex-direction:column}
.vz-m{display:flex;align-items:center;gap:16px;padding:12px 14px;min-height:56px}
.vz-m+.vz-m{border-top:1px solid var(--line)}
.vz-m .tx{flex:1;min-width:0}
.vz-m .tx b{font:600 13px var(--sans)}
.vz-m .tx small{display:block;margin-top:2px;color:var(--mute);font:12px/1.4 var(--sans)}
.vz-m .sz{flex:none;font:12px var(--mono);color:var(--mute);min-width:70px;text-align:right}
.vz-m .ctl{flex:none;display:flex;gap:8px;align-items:center}
.vz-use{font:600 12.5px var(--sans);color:var(--ok);display:flex;align-items:center;gap:6px}
.vz-bar{width:160px;height:6px;border-radius:3px;background:var(--line);overflow:hidden}
.vz-bar i{display:block;height:100%;background:var(--accent);transition:width .3s}
.vz-key{display:flex;gap:8px;align-items:center}
.vz-key .st-ok{white-space:nowrap}
.vz-key input{width:260px}
@media (prefers-reduced-motion:reduce){.vz-bar i{transition:none}}
`;
document.head.append(vozCss);

const VZ_LANGS = [['es', 'Español'], ['en', 'Inglés'], ['pt', 'Portugués'], ['auto', 'Detectar solo']];
const vzSize = n => !n ? '' : n >= 1e9 ? (n / 1e9).toLocaleString('es-AR', { maximumFractionDigits: 1 }) + ' GB' : Math.round(n / 1e6) + ' MB';

let vzState = null;   // última respuesta de /api/voz
let vzTimer = 0;      // sondeo mientras haya una descarga
let vzAt = 0;         // cuándo se pidió por última vez: entrar a la sección vuelve a preguntar, repintar no

async function vzLoad() {
  vzAt = Date.now();
  try { vzState = await api('GET', '/api/voz'); } catch (e) { fail(e); vzState = vzState || { models: [] }; }
  vzRepaint();
  clearTimeout(vzTimer);
  // Mientras algo se descarga se vuelve a preguntar; se corta solo si se cerró Ajustes o se fue a otra sección.
  if (vzState.models?.some(m => m.downloading)) vzTimer = setTimeout(() => { if (document.querySelector('.vz-models')) vzLoad(); }, 1500);
}

function vzRepaint() {
  const b = document.querySelector('.st-body');
  if (!b || !b.querySelector('.vz-root')) return;
  const y = b.scrollTop;
  b.replaceChildren(...stVoz());
  b.scrollTop = y;
}

const vzCfg = () => ({ provider: 'local', model: 'large-v3', lang: 'es', fallback: true, groqModel: 'whisper-large-v3-turbo', ...(S.settings.voice || {}) });
const vzSave = patch => { saveSettings({ voice: { ...vzCfg(), ...patch } }); vzRepaint(); };

function vzModelRow(m, cfg, local) {
  const inUse = cfg.model === m.id;
  let right;
  if (m.downloading) {
    const pct = m.size ? Math.min(99, Math.round(100 * m.onDisk / m.size)) : 0;
    right = [h('div', { class: 'vz-bar', role: 'progressbar', 'aria-valuenow': String(pct), 'aria-valuemin': '0', 'aria-valuemax': '100', 'aria-label': `Descargando ${m.label}` }, h('i', { style: { width: pct + '%' } })),
      h('span', { class: 'sz' }, m.size ? `${pct} %` : 'bajando…')];
  } else if (m.downloaded) {
    // El elegido no se puede borrar (el servidor tampoco lo deja): en vez de un botón muerto, no se ofrece.
    right = inUse ? [h('span', { class: 'vz-use', title: 'Para borrarlo, elegí otro modelo antes' }, '● En uso')] : [h('button', { class: 'btn', onclick: () => vzSave({ model: m.id }) }, 'Usar'),
      h('button', { class: 'btn', onclick: async () => {
        if (!(await confirmBox(`¿Borrar ${m.label} de esta PC? Libera ${vzSize(m.onDisk)}. Se puede volver a descargar.`, 'Borrar', { danger: true }))) return;
        try { await api('DELETE', `/api/voz/modelos/${m.id}`); toast(`${m.label} borrado`, 'var(--ok)'); } catch (e) { fail(e); }
        vzLoad();
      } }, 'Borrar')];
  } else {
    right = [h('button', { class: 'btn', disabled: !local, title: local ? '' : 'Falta whisper-local en esta PC', onclick: async () => {
      try { await api('POST', `/api/voz/modelos/${m.id}`); toast(`Descargando ${m.label}…`); } catch (e) { fail(e); }
      vzLoad();
    } }, 'Descargar')];
  }
  return h('div', { class: 'vz-m' },
    h('div', { class: 'tx' }, h('b', {}, m.label), h('small', {}, m.note), m.error ? h('small', { class: 'st-err' }, m.error) : null),
    h('span', { class: 'sz' }, vzSize(m.size || m.onDisk)),
    h('div', { class: 'ctl' }, ...right));
}

function stVoz() {
  if (Date.now() - vzAt > 3000) vzLoad(); // al entrar a la sección: el estado de los modelos puede haber cambiado
  if (!vzState) { return [h('div', { class: 'vz-root' }, h('h3', {}, 'Voz'), h('p', { class: 'st-hint' }, 'Cargando…'))]; }
  const cfg = vzCfg(), v = vzState;
  const key = h('input', { type: 'password', autocomplete: 'off', spellcheck: 'false', placeholder: v.hasGroqKey ? 'Pegá otra para reemplazarla' : 'gsk_…', 'aria-label': 'Key de Groq' });
  const saveKey = async () => {
    if (!key.value.trim()) { toast('Pegá la key', 'var(--bad)'); return; }
    try { await api('PUT', '/api/voz/groq', { key: key.value.trim() }); key.value = ''; toast('Key de Groq guardada', 'var(--ok)'); } catch (e) { fail(e); }
    vzLoad();
  };
  const delKey = async () => {
    if (!(await confirmBox('¿Borrar la key de Groq guardada en esta PC?', 'Borrar key', { danger: true }))) return;
    try { await api('DELETE', '/api/voz/groq'); toast('Key borrada', 'var(--ok)'); } catch (e) { fail(e); }
    vzLoad();
  };
  const cur = v.models?.find(m => m.id === cfg.model);
  const localOk = v.local && cur?.downloaded;
  const warn = cfg.provider === 'local' && !localOk ? h('p', { class: 'st-err', style: { padding: '10px 14px' } },
    !v.local ? 'Falta whisper-local en esta PC: el dictado local no anda. Usá Groq.' : `El modelo elegido (${cur?.label || cfg.model}) no está descargado: bajalo abajo o elegí otro.`)
    : cfg.provider === 'groq' && !v.hasGroqKey ? h('p', { class: 'st-err', style: { padding: '10px 14px' } }, 'Falta la key de Groq.') : null;
  return [h('div', { class: 'vz-root' }),
    h('h3', {}, 'Voz'),
    h('p', { class: 'st-sub' }, 'Dictado por voz, en la PC y en el celular. Se transcribe con Groq (en su nube) o con un modelo Whisper en esta PC.'),
    stGroup('Transcripción',
      stRow('Con qué transcribir', cfg.provider === 'groq' ? 'El audio sale de la PC hacia Groq. Responde en menos de un segundo.' : 'El audio no sale de la PC. Más lento: corre en el procesador.',
        stSeg([['local', 'En esta PC'], ['groq', 'Groq']], cfg.provider, p => vzSave({ provider: p }))),
      stRow('Idioma', 'Decirlo de antemano mejora la precisión.', stSelect(VZ_LANGS, cfg.lang, l => vzSave({ lang: l }))),
      warn),
    stGroup('Groq',
      stRow('Key', v.hasGroqKey ? 'Hay una guardada en ~/privado/voz (permisos 600). No se vuelve a mostrar.' : 'Se crea en console.groq.com › API Keys. Se guarda solo en esta PC.',
        h('div', { class: 'vz-key' }, v.hasGroqKey ? h('span', { class: 'st-ok' }, '✓ Guardada') : null, key,
          h('button', { class: 'primary', onclick: saveKey }, 'Guardar'), v.hasGroqKey ? h('button', { class: 'btn', onclick: delKey }, 'Borrar') : null)),
      stRow('Modelo de Groq', '', stSelect([['whisper-large-v3-turbo', 'Whisper Large v3 Turbo (rápido)'], ['whisper-large-v3', 'Whisper Large v3 (más preciso)']], cfg.groqModel, m => vzSave({ groqModel: m }))),
      stRow('Si Groq falla, usar el modelo de esta PC', 'Sin conexión o con la key vencida, transcribe el modelo local elegido abajo.', stSwitch(cfg.fallback, f => vzSave({ fallback: f })))),
    stGroup('Modelos en esta PC',
      v.local ? h('p', { class: 'st-hint' }, 'Se descargan de Hugging Face a la carpeta de whisper-local. El elegido es el que usa el dictado local y el respaldo de Groq.')
        : h('p', { class: 'st-err', style: { padding: '10px 14px' } }, 'Falta whisper-local (faster-whisper) en esta PC: no se pueden descargar ni usar modelos locales.'),
      h('div', { class: 'vz-models' }, ...(v.models || []).map(m => vzModelRow(m, cfg, v.local)))),
  ];
}
