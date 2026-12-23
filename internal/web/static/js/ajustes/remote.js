// Paneles de Ajustes: acceso remoto, avisos y sistema. Cada uno devuelve un elemento que settings.js
// pone en su sección. Usan `h`, `api`, `toast`, `fail`, `confirmBox`, `S` y los ayudantes st* de
// settings.js (se cargan después): solo se tocan dentro de funciones.

// Acceso desde fuera de la PC (celular, otra máquina) por Tailscale. Se configura solo desde esta PC:
// el servidor rechaza /api/remote y los ajustes cuando el pedido viene por el proxy.
function remotePanel() {
  const host = h('div', { class: 'st-stack' }, h('p', { class: 'st-hint' }, 'Consultando Tailscale…'));
  (async () => {
    let info;
    try { info = await api('GET', '/api/remote'); } catch (e) { host.replaceChildren(h('p', { class: 'st-err' }, String(e.message || e))); return; }
    const ts = info.tailscale || {};
    const cfg = { ...(info.settings || {}) };
    const users = h('input', { value: cfg.allowedUsers || ts.login || '', placeholder: 'tu-usuario@mail.com', spellcheck: 'false' });
    const qr = h('div');

    const check = (ok, yes, no) => h('span', { class: ok ? 'st-ok' : 'st-warn' }, (ok ? '✔ ' : '✖ ') + (ok ? yes : no));
    const steps = ts.installed ? [
      stRow('Tailscale conectado', 'Sin Tailscale solo se entra desde esta PC.', check(ts.running, 'como ' + (ts.login || '?'), 'iniciá sesión en Tailscale')),
      stRow('Nombre de esta PC', 'Activá MagicDNS y HTTPS en la consola de Tailscale.', check(!!ts.dnsName, ts.dnsName, 'todavía sin nombre')),
      stRow('Puerta HTTPS', 'Se crea una vez; el servidor sigue escuchando solo en 127.0.0.1.', check(ts.serving, 'activa', 'corré: tailscale serve --bg ' + info.port)),
    ] : [stRow('Tailscale', 'Es la red privada por la que se llega desde el celular.', check(false, '', 'no está instalado (en Omarchy: pacman -S tailscale)'))];

    const drawLink = () => {
      if (!info.linkUrl || !cfg.enabled) { qr.replaceChildren(h('p', { class: 'st-hint' }, 'Cuando Tailscale tenga nombre y el acceso esté permitido y guardado, acá aparece el QR para vincular el celular.')); return; }
      const box = h('div', { class: 'st-qr' });
      const draw = () => { const q = qrcode(0, 'M'); q.addData(info.linkUrl); q.make(); box.innerHTML = q.createSvgTag({ cellSize: 4, margin: 2 }); };
      if (window.qrcode) draw();
      else { const s = document.createElement('script'); s.src = '/static/vendor/qrcode.min.js'; s.onload = draw; document.head.append(s); }
      qr.replaceChildren(h('div', { class: 'st-qrrow' }, box, h('div', { class: 'st-stack' },
        h('b', {}, 'Vincular un celular'),
        h('p', { class: 'st-hint' }, '1. En el celular, abrí la app Tailscale (misma cuenta). 2. Escaneá el QR con la cámara. Queda vinculado 30 días.'),
        h('div', {}, h('button', { class: 'btn', onclick: async () => {
          if (!(await confirmBox('Esto desvincula todos los dispositivos. ¿Rotar la clave?', 'Rotar clave', { danger: true }))) return;
          try { info = await api('POST', '/api/remote/rotate'); drawLink(); toast('Clave rotada: los dispositivos se desvincularon', '#ffb454'); } catch (e) { fail(e); }
        } }, 'Rotar clave (desvincula todo)')))));
    };

    const sw = stSwitch(!!cfg.enabled, v => { cfg.enabled = v; });
    const save = async () => {
      try {
        const out = await api('PUT', '/api/settings', { remote: { enabled: cfg.enabled, allowedUsers: users.value.trim() } });
        S.settings.remote = out.remote; cfg.enabled = out.remote.enabled;
        info = await api('GET', '/api/remote'); drawLink(); toast('Acceso remoto guardado');
      } catch (e) { fail(e); }
    };
    host.replaceChildren(
      h('p', { class: 'st-hint' }, 'Dos capas: Tailscale (solo tus dispositivos llegan a esta PC, sin abrir puertos) y esta app (usuario permitido y dispositivo vinculado). Desde afuera solo se ven y manejan sesiones; ajustes, archivos, abrir cosas en la PC y aplicar un run quedan solo acá.'),
      stGroup('Estado', ...steps),
      ts.funnel ? h('p', { class: 'st-err' }, '⚠ Funnel está activo: esto queda publicado en internet. Desactivalo con: tailscale funnel off. Igual la app rechaza esos pedidos.') : null,
      stGroup('Permiso',
        stRow('Permitir el acceso remoto', 'Apagado por defecto.', sw),
        stRow('Usuarios de Tailscale permitidos', 'Separados por coma. Normalmente solo vos.', users)),
      h('div', {}, h('button', { class: 'primary', onclick: save }, 'Guardar')),
      qr);
    drawLink();
  })();
  return host;
}

// Avisos: notificación del escritorio y aviso al celular por ntfy (app gratis; el tema es el "secreto").
function alertsPanel() {
  const cur = { ...(S.settings.alerts || {}) };
  const sw = key => stSwitch(!!cur[key], v => { cur[key] = v; autosave(); });
  // Todo se guarda solo: antes los interruptores se aplicaban al instante en otros paneles y acá hacía falta «Guardar».
  let timer;
  const autosave = () => { clearTimeout(timer); timer = setTimeout(() => save(), 500); };
  const server = h('input', { value: cur.ntfyServer || 'https://ntfy.sh', spellcheck: 'false', onchange: autosave });
  const topic = h('input', { value: cur.ntfyTopic || '', placeholder: 'un-nombre-largo-y-dificil-de-adivinar', spellcheck: 'false', onchange: autosave });
  const collect = () => ({ ...cur, ntfyServer: server.value.trim(), ntfyTopic: topic.value.trim() });
  const save = async () => {
    try { const out = await api('PUT', '/api/settings', { alerts: collect() }); S.settings.alerts = out.alerts; toast('Cambios guardados'); return true; } catch (e) { fail(e); return false; }
  };
  return h('div', { class: 'st-stack' },
    stGroup('Cuándo avisar',
      stRow('Cuando una sesión termina', '', sw('onDone')),
      stRow('Cuando una sesión te necesita', 'Permiso, pregunta o diálogo esperando.', sw('onAttention')),
      stRow('Cuando una sesión falla', '', sw('onError'))),
    stGroup('Escritorio',
      stRow('Notificación del sistema', '', sw('native')),
      stRow('Solo si no estás mirando la ventana', '', sw('onlyUnfocused'))),
    stGroup('Celular (ntfy)',
      h('p', { class: 'st-hint' }, 'Instalá la app ntfy en el celular y suscribite al mismo tema. Quien conozca el tema ve los avisos: usá uno largo y difícil de adivinar.'),
      stRow('Avisar al celular', '', sw('phone')),
      stRow('Incluir qué sesión y qué pasó', 'Apagado: llega un aviso genérico.', sw('phoneDetail')),
      stRow('Servidor', '', server), stRow('Tema', '', topic)),
    h('div', { class: 'st-actions' },
      h('button', { class: 'btn', onclick: async () => { if (!(await save())) return; try { await api('POST', '/api/test-phone'); toast('Aviso de prueba enviado'); } catch (e) { fail(e); } } }, 'Enviar aviso de prueba')));
}

// Claude Code: versión instalada y botón para actualizar. Actualizar no toca las sesiones abiertas: siguen con la versión
// vieja hasta reiniciarse, así que después de actualizar se reinician las de Claude (retoman su conversación con --resume).
// Por eso la confirmación dice cuántas son y cuáles están trabajando: lo que esté en curso se interrumpe.
function claudeGroup() {
  const row = h('div', { class: 'st-row' }, h('div', { class: 'tx' }, h('b', {}, 'Claude Code'), h('small', {}, 'Consultando versión…')));
  const group = stGroup('Claude Code', row);
  const paint = (title, hint, ctl) => row.replaceChildren(h('div', { class: 'tx' }, h('b', {}, title), h('small', {}, hint)), h('div', { class: 'ctl' }, ctl));
  const load = async () => {
    let v;
    try { v = await api('GET', '/api/claude/version'); } catch (e) { paint('Claude Code', String(e.message || e)); return; }
    const cur = v.installed || 'desconocida';
    if (!v.canUpdate) return paint(`Versión ${cur}`, 'Está instalado sin mise: actualizalo con el mismo instalador que usaste.');
    if (!v.latest) return paint(`Versión ${cur}`, 'Estás en la última.');
    paint(`Versión ${cur}`, `Hay una nueva: ${v.latest}.`, h('button', { class: 'btn', onclick: () => update(v) }, 'Actualizar'));
  };
  const update = async v => {
    const claude = S.sessions.filter(s => s.kind === 'claude' && s.alive);
    const busy = claude.filter(s => s.state === 'working' || s.state === 'attention');
    let msg = `Se actualiza Claude Code de ${v.installed} a ${v.latest}.\n\nSe van a cerrar y reabrir ${claude.length} sesiones de Claude para que usen la versión nueva. Cada una retoma su conversación.`;
    if (busy.length) msg += `\n\nEstán haciendo algo ahora (${busy.length}) y se interrumpen:\n` + busy.map(s => `• ${sName(s)}: ${stateTxt(s)}`).join('\n');
    else msg += '\n\nNinguna está trabajando en este momento.';
    if (!(await confirmBox(msg + '\n\n¿Seguro que querés actualizar?', 'Actualizar', { title: 'Actualizar Claude Code', danger: busy.length > 0 }))) return;
    paint('Claude Code', 'Actualizando… puede tardar un minuto.');
    let r;
    try { r = await api('POST', '/api/claude/update'); } catch (e) { fail(e); return load(); }
    for (const s of claude) { try { await api('POST', `/api/sessions/${s.id}/restart`); } catch (e) { fail(e); } }
    toast(`Claude Code ${r.installed}: sesiones reabiertas`);
    load();
  };
  load();
  return group;
}

// Sistema: inicio automático con la sesión y reinicio del servidor.
function systemPanel() {
  const host = h('div', { class: 'st-stack' });
  (async () => {
    let on = false;
    try { on = (await api('GET', '/api/autostart')).on; } catch (e) { host.replaceChildren(h('p', { class: 'st-err' }, String(e.message || e))); return; }
    const sw = stSwitch(on, async v => {
      try { const r = await api('PUT', '/api/autostart', { on: v }); toast(r.on ? 'Va a arrancar con tu sesión' : 'Ya no arranca solo'); } catch (err) { fail(err); }
    });
    host.replaceChildren(
      claudeGroup(),
      stGroup('Arranque', stRow('Arrancar con mi sesión', 'Servicio de usuario de systemd.', sw)),
      stGroup('Servidor',
        stRow('Reiniciar el servidor', 'Corta las terminales y las reabre solas: cada claude retoma su conversación. Los workers en curso quedan interrumpidos. Sirve para tomar una versión nueva del programa.',
          h('button', { class: 'btn', onclick: async () => {
            if (!(await confirmBox('¿Reiniciar el servidor? Las sesiones se reabren solas y retoman su conversación.', 'Reiniciar', { danger: true }))) return;
            try { await api('POST', '/api/restart'); toast('Reiniciando… la ventana se reconecta sola'); } catch (e) { fail(e); }
          } }, 'Reiniciar'))));
  })();
  return host;
}
