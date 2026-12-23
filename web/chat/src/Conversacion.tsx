import { useEffect, useMemo, useRef, useState } from 'react';
import { api, type Pedido } from './api';
import { Chips } from './Chips';
import { Compositor } from './Compositor';
import { TarjetaHerramienta } from './Herramienta';
import { MenuVista, useVista } from './Vista';
import { Mapa } from './Mapa';
import { MenuPermisos } from './Permisos';
import { AroContexto } from './Uso';
import { Markdown } from './Markdown';
import { TarjetaPermiso } from './Permiso';
import { mensajeInterno, NOMBRE_INTERNO, partirTurnos, resumenTurno, type Bloque, type Mensaje } from './reductor';
import { useConversacion, type Conexion } from './useConversacion';

// Lo que el manager sabe de la sesión y la isla muestra en el pie (lo pasa el JS plano en cada refresco).
export interface Info {
  cwd: string;
  rama?: string;
  cuenta?: string;
  cuentaId?: string; // nombre de la cuenta en el manager (para pedir su catálogo de modelos)
  color?: string;
  modelo?: string; // el elegido para la sesión ("" = el de la cuenta)
  modeloActual?: string; // el que informa claude
  esfuerzo?: string;
  permisos?: string; // modo de permisos: "" (el de arranque, automático), default, acceptEdits, auto o bypassPermissions
}

const AVISO: Partial<Record<Conexion, string>> = {
  conectando: 'Cargando la conversación…',
  reconectando: 'Se perdió la conexión. Reconectando…',
  error: 'No se pudo cargar la conversación.',
};

export function Conversacion({ sid, info }: { sid: string; info: Info }) {
  const { estado, conexion, error, cargando, enviar, interrumpir } = useConversacion(sid);
  const pedidos = usePedidos(sid);
  const hilo = useRef<HTMLDivElement>(null);
  const raiz = useRef<HTMLDivElement>(null);
  const vista = useVista(raiz);
  const abajo = useRef(true);
  const arrastrando = useRef(false); // el puntero está apretado sobre el hilo (arrastrando la barra o seleccionando)
  const [lejos, setLejos] = useState(false); // subiste a leer: aparece el botón para bajar

  // Los resultados de herramientas se muestran dentro de su tarjeta, no como mensajes sueltos.
  const resultados = useMemo(() => {
    const m = new Map<string, Bloque>();
    for (const msg of estado.mensajes) for (const b of msg.bloques) if (b.tipo === 'tool_result') m.set(b.id, b);
    return m;
  }, [estado.mensajes]);

  // Una carga entera (abrir o retomar) siempre termina en el final.
  useEffect(() => { if (cargando) abajo.current = true; }, [cargando]);

  // Auto-scroll solo si ya estabas abajo: si subiste a leer, no te arrastra de vuelta.
  useEffect(() => {
    const el = hilo.current;
    if (el && abajo.current) el.scrollTop = el.scrollHeight;
  }, [estado.mensajes, pedidos.lista]);

  // El alto también cambia sin mensajes nuevos: el chat estaba oculto (otra pestaña o sesión) y se muestra, crece la caja de
  // texto, se abre la terminal de abajo o termina de cargar una imagen. Ninguno de esos casos dispara un evento de scroll, así
  // que el ResizeObserver mira el hilo (su alto visible) y la columna (el contenido) y, si estabas abajo, vuelve a bajar.
  useEffect(() => {
    const el = hilo.current;
    const col = el?.firstElementChild;
    if (!el || !col) return;
    const ro = new ResizeObserver(() => { if (abajo.current) el.scrollTop = el.scrollHeight; });
    ro.observe(el);
    ro.observe(col);
    return () => ro.disconnect();
  }, []);

  const [abiertos, setAbiertos] = useState<Set<number>>(new Set());
  const [nota, setNota] = useState('');
  // claude cierra un turno interrumpido como error (error_during_execution), igual que uno que falló de verdad. La isla sabe
  // cuándo se apretó Parar: ese turno se muestra como cortado, no como error. Se olvida al mandar el próximo mensaje.
  const [corte, setCorte] = useState(false);
  const parar = () => { setCorte(true); interrumpir(); };
  const trabajando = conexion === 'abierta' && estado.mensajes.length > 0 && estado.resultado === null;
  const turnos = useMemo(() => partirTurnos(estado.mensajes), [estado.mensajes]);
  // En una sesión larga (cientos de turnos) se muestran solo los últimos; los anteriores quedan juntos en una línea. Así el hilo
  // no es una pared de líneas plegadas y el navegador pinta mucho menos al scrollear.
  const [verTodos, setVerTodos] = useState(false);
  const ocultos = verTodos ? 0 : Math.max(0, turnos.length - TURNOS_VISIBLES);

  return (
    <div className="cc" ref={raiz} style={vista.estilo}>
      <div className="cc-cuerpo">
      <MenuVista vista={vista} />
      {/* Seguir el final depende de lo que hacés vos, no de cualquier evento de scroll: el navegador también mueve el scroll
          solo (scroll anchoring mientras claude escribe, una tarjeta que se pliega, una imagen que carga, el scroll suave del
          botón de bajar) y, si en ese instante la distancia superaba el margen, el chat dejaba de seguir sin que tocaras nada.
          Deja de seguir: rueda o teclas hacia arriba, o arrastrar la barra. Vuelve a seguir: llegar al final. */}
      <div className={'cc-hilo' + (cargando ? ' cc-cargando' : '')} ref={hilo} tabIndex={-1} aria-busy={cargando}
        onWheel={(e) => { if (e.deltaY < 0) abajo.current = false; }}
        onKeyDown={(e) => { if (['ArrowUp', 'PageUp', 'Home'].includes(e.key)) abajo.current = false; }}
        onPointerDown={() => {
          arrastrando.current = true;
          // en window: si se suelta fuera del hilo, el pointerup no le llega y quedaría trabado
          addEventListener('pointerup', () => { arrastrando.current = false; }, { once: true });
        }}
        onTouchStart={() => { arrastrando.current = true; }}
        onTouchEnd={() => { arrastrando.current = false; }}
        onScroll={(e) => {
          const el = e.currentTarget;
          const falta = el.scrollHeight - el.scrollTop - el.clientHeight;
          if (falta < 80) abajo.current = true;
          else if (arrastrando.current) abajo.current = false;
          setLejos(falta > 400);
        }}>
        <div className="cc-columna">
          {estado.mensajes.length === 0 && (conexion === 'abierta' || conexion === 'inactiva') &&
            <p className="cc-vacio">Escribile algo a Claude para empezar. La conversación es la misma que en la terminal.</p>}
          {ocultos > 0 && (
            <button type="button" className="cc-plegado" aria-expanded="false" onClick={() => setVerTodos(true)}>
              ▸ {ocultos} turnos anteriores
            </button>
          )}
          {turnos.map((t, i) => i < ocultos ? null :
            // Los turnos anteriores al último quedan plegados en una línea con lo que hizo Claude.
            i < turnos.length - 1 && !abiertos.has(t.id)
              ? <div key={t.id} data-turno={t.id}><TurnoPlegado mensajes={t.mensajes} ms={estado.duraciones[t.id]} alAbrir={() => setAbiertos((a) => new Set(a).add(t.id))} /></div>
              : (
                <div key={t.id} className="cc-turno" data-turno={t.id}>
                  {i < turnos.length - 1 && (
                    <button type="button" className="cc-plegado" aria-expanded="true" onClick={() => setAbiertos((a) => { const n = new Set(a); n.delete(t.id); return n; })}>
                      ▾ Plegar turno
                    </button>
                  )}
                  {t.mensajes.map((m) => <MensajeHilo key={m.id} sid={sid} m={m} resultados={resultados} />)}
                </div>
              ))}
          {trabajando && pedidos.lista.length === 0 && <p className="cc-escribiendo" role="status"><i />Escribiendo…</p>}
          {estado.resultado && estado.resultado.esError && estado.resultado.subtipo !== 'cortado' && (corte
            ? <p className="cc-pie-turno">Cortaste el turno.</p>
            : <p className="cc-pie-turno cc-pie-error">El turno terminó con error.</p>
          )}
          {/* Ancla del final: el navegador mantiene a la vista el nodo de anclaje cuando el contenido crece (scroll
              anchoring). Todo lo demás está excluido, así que si estás abajo el ancla queda pegada al final sin depender del
              JS; si subiste a leer, el ancla no está a la vista y el navegador no mueve nada. */}
          <div className="cc-ancla" aria-hidden="true" />
        </div>
      </div>
      <Mapa turnos={turnos} hilo={hilo} alIr={(id) => { abajo.current = false; setVerTodos(true); setAbiertos((a) => new Set(a).add(id)); }} />
      {lejos && (
        <button type="button" className="cc-bajar" aria-label="Bajar al final de la conversación" title="Bajar al final"
          onClick={() => { abajo.current = true; hilo.current?.scrollTo({ top: hilo.current.scrollHeight, behavior: 'smooth' }); }}>
          <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 5v14M6 13l6 6 6-6" /></svg>
        </button>
      )}
      </div>

      <div className="cc-inferior">
        <div className="cc-columna">
          {AVISO[conexion] && <p className="cc-aviso" role="status">{AVISO[conexion]}</p>}
          {error && <p className="cc-error" role="alert">{error}</p>}
          {nota && <p className="cc-aviso" role="status">{nota}</p>}
          {pedidos.lista.map((p) => <TarjetaPermiso key={p.id} pedido={p} alResolver={pedidos.quitar} />)}
          <Compositor
            sid={sid}
            deshabilitado={conexion === 'conectando'}
            trabajando={trabajando}
            alEnviar={(t, imgs) => { setNota(''); setCorte(false); return enviar(t, imgs); }}
            acciones={<MenuPermisos sid={sid} modo={info.permisos ?? ''} avisar={setNota} />}
            alInterrumpir={parar}
            pie={<><AroContexto sid={sid} usados={estado.contexto.usados} ventana={estado.contexto.ventana} /><Chips sid={sid} info={info} trabajando={trabajando} avisar={setNota} /></>}
          />
          <div className="cc-estado">
            <span className="cc-mono" title={info.cwd}>{corta(info.cwd)}</span>
            {info.rama && <span className="cc-mono">{info.rama}</span>}
            {info.cuenta && <span><i className="cc-punto" style={{ background: info.color }} aria-hidden="true" />cuenta {info.cuenta}</span>}
          </div>
        </div>
      </div>
    </div>
  );
}

// corta deja las dos últimas carpetas: la ruta entera no entra y lo que distingue es el final.
const corta = (p: string) => p.split('/').filter(Boolean).slice(-2).join('/');

function MensajeHilo({ sid, m, resultados }: { sid: string; m: Mensaje; resultados: Map<string, Bloque> }) {
  if (m.rol === 'herramienta') return null;
  if (m.rol === 'usuario') {
    // Lo que no escribiste vos (resumen de compactación, aviso de tarea) va como marca, con el texto a mano por si interesa.
    const interno = mensajeInterno(m);
    if (interno) return (
      <details className="cc-interno">
        <summary>{NOMBRE_INTERNO[interno]}</summary>
        <div className="cc-interno-texto">{m.bloques[0]?.texto}</div>
      </details>
    );
    const imgs = m.imagenes ?? [];
    return (
      <div className="cc-usuario-caja">
        {imgs.length > 0 && (
          <div className="cc-usuario-imgs">
            {imgs.map((n, i) => n
              ? <a key={i} href={api.urlImagen(sid, n)} target="_blank" rel="noreferrer" title={`Imagen #${i + 1}`}><img src={api.urlImagen(sid, n)} alt={`Imagen #${i + 1}`} /></a>
              : <span key={i} className="cc-img-etiqueta">Imagen #{i + 1}</span>)}
          </div>
        )}
        {m.bloques[0]?.texto && <div className="cc-usuario">{m.bloques[0].texto}</div>}
      </div>
    );
  }
  return (
    <div className="cc-asistente">
      {m.bloques.map((b, i) =>
        b.tipo === 'text' ? <Markdown key={i} texto={b.texto} sid={sid} />
        : b.tipo === 'tool_use' ? <TarjetaHerramienta key={i} bloque={b} resultado={resultados.get(b.id)} />
        : null /* el razonamiento llega vacío (ver docs/F0-conversacion.md del IDE) */)}
    </div>
  );
}

// «▸ Turno anterior · trabajó 4 min · editó 2 archivos · 3 comandos · 5 lecturas». Lo que es cero no se muestra.
const TURNOS_VISIBLES = 12;

function TurnoPlegado({ mensajes, ms, alAbrir }: { mensajes: Mensaje[]; ms?: number; alAbrir: () => void }) {
  const r = resumenTurno(mensajes);
  const primero = mensajes[0]?.rol === 'usuario' ? mensajes[0].bloques[0]?.texto ?? '' : '';
  const interno = mensajeInterno(mensajes[0]);
  const partes = [interno ? NOMBRE_INTERNO[interno] : primero ? `«${primero.length > 60 ? primero.slice(0, 60) + '…' : primero}»` : 'Turno anterior'];
  if (ms) partes.push(`trabajó ${ms < 60000 ? `${Math.max(1, Math.round(ms / 1000))} s` : `${Math.round(ms / 60000)} min`}`);
  if (r.archivos) partes.push(`editó ${r.archivos} ${r.archivos === 1 ? 'archivo' : 'archivos'}`);
  if (r.comandos) partes.push(`${r.comandos} ${r.comandos === 1 ? 'comando' : 'comandos'}`);
  if (r.lecturas) partes.push(`${r.lecturas} ${r.lecturas === 1 ? 'lectura' : 'lecturas'}`);
  return <button type="button" className="cc-plegado" aria-expanded="false" onClick={alAbrir}>▸ {partes.join(' · ')}</button>;
}

// usePedidos: los permisos abiertos de esta sesión. Se vuelven a pedir cada vez que el servidor avisa un cambio (el JS plano
// reenvía su aviso como el evento «cm:changed»).
function usePedidos(sid: string) {
  const [lista, setLista] = useState<Pedido[]>([]);
  useEffect(() => {
    let vivo = true;
    const cargar = () => api.permisos().then((ps) => vivo && setLista(ps.filter((p) => p.sid === sid))).catch(() => {});
    cargar();
    addEventListener('cm:changed', cargar);
    return () => { vivo = false; removeEventListener('cm:changed', cargar); };
  }, [sid]);
  return { lista, quitar: (id: string) => setLista((l) => l.filter((p) => p.id !== id)) };
}
