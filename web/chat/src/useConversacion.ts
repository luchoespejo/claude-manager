import { useCallback, useEffect, useReducer, useRef, useState } from 'react';
import { api } from './api';
import { aplicar, estadoInicial, type Estado, type EventoServidor } from './reductor';

// Códigos de cierre del servidor (internal/app/chat_http.go).
const CIERRE_RECARGAR = 4000; // el «desde» pedido salió del buffer: pedir todo de nuevo
const CIERRE_FIN = 4002; // claude terminó

type Accion = { tipo: 'evento'; ev: EventoServidor } | { tipo: 'lote'; evs: EventoServidor[] } | { tipo: 'reiniciar' };

function reducir(s: Estado, a: Accion): Estado {
  if (a.tipo === 'evento') return aplicar(s, a.ev);
  if (a.tipo === 'lote') return a.evs.reduce(aplicar, s);
  return estadoInicial();
}

// Al retomar, el servidor reenvía todo el historial por el socket, un evento por mensaje. Aplicado de a uno, cada evento era
// un render y el scroll recorría la conversación a la vista. Los eventos se juntan y se aplican de a lote, una vez por cuadro;
// y mientras dura esa ráfaga el hilo queda oculto («cargando»): aparece ya en el final cuando pasan CALMA_MS sin eventos,
// o a lo sumo a los CARGA_MAX_MS (si claude está escribiendo, los eventos no paran).
const CALMA_MS = 80;
const CARGA_MAX_MS = 1500;

// inactiva: hay historial pero claude no corre (arranca recién al mandar un mensaje: mirar no cuesta un proceso).
export type Conexion = 'conectando' | 'abierta' | 'reconectando' | 'inactiva' | 'error';

/**
 * Conversación de una sesión en modo chat (portado del IDE). Primero carga el historial por HTTP sin arrancar claude. Si claude
 * corre, se conecta por WebSocket; si no, queda «inactiva» hasta que se manda un mensaje. El WebSocket se reconecta pidiendo
 * «desde el último seq que vi», así no se pierde ni se repite nada.
 */
export function useConversacion(sid: string) {
  const [estado, despachar] = useReducer(reducir, undefined, estadoInicial);
  const [conexion, setConexion] = useState<Conexion>('conectando');
  const [error, setError] = useState('');
  const [cargando, setCargando] = useState(true);
  const ws = useRef<WebSocket | null>(null);
  const ultimoSeq = useRef(0);
  ultimoSeq.current = estado.ultimoSeq;
  const conectarRef = useRef<(desdeCero?: boolean) => Promise<void>>(() => Promise.resolve());

  useEffect(() => {
    let vivo = true;
    let temporizador: ReturnType<typeof setTimeout> | undefined;
    let intento = 0;
    let cola: EventoServidor[] = [];
    let cuadro = 0;
    let calma: ReturnType<typeof setTimeout> | undefined;
    let tope: ReturnType<typeof setTimeout> | undefined;
    const terminarCarga = () => { clearTimeout(calma); clearTimeout(tope); setCargando(false); };
    const empezarCarga = () => {
      setCargando(true);
      clearTimeout(calma); clearTimeout(tope);
      calma = setTimeout(terminarCarga, CALMA_MS * 3); // si no llega nada, se muestra igual
      tope = setTimeout(terminarCarga, CARGA_MAX_MS);
    };
    const volcar = () => {
      cuadro = 0;
      const evs = cola;
      cola = [];
      if (vivo && evs.length) despachar({ tipo: 'lote', evs });
    };
    const recibir = (ev: EventoServidor) => {
      cola.push(ev);
      if (!cuadro) cuadro = requestAnimationFrame(volcar);
      clearTimeout(calma);
      calma = setTimeout(terminarCarga, CALMA_MS);
    };
    despachar({ tipo: 'reiniciar' });
    ultimoSeq.current = 0;
    setConexion('conectando');
    setError('');

    // Se resuelve cuando el socket queda abierto (o falla): enviar() la espera.
    // desdeCero pide la conversación entera y la reemplaza al abrir (antes de que lleguen los eventos, que vienen después del
    // onopen): sin parpadeo de hilo vacío.
    const conectar = (desdeCero = false) => new Promise<void>((listo) => {
      if (!vivo) return listo();
      ws.current?.close();
      const proto = location.protocol === 'https:' ? 'wss' : 'ws';
      const s = new WebSocket(`${proto}://${location.host}/ws/convo/${sid}?desde=${desdeCero ? 0 : ultimoSeq.current}`);
      ws.current = s;
      s.onopen = () => {
        intento = 0;
        if (desdeCero) { despachar({ tipo: 'reiniciar' }); ultimoSeq.current = 0; empezarCarga(); }
        setConexion('abierta');
        listo();
      };
      s.onmessage = (m) => {
        try { recibir(JSON.parse(String(m.data)) as EventoServidor); } catch { /* una línea rota no tira la conversación */ }
      };
      s.onclose = (e) => {
        listo();
        if (!vivo || ws.current !== s) return;
        if (e.code === CIERRE_FIN) return setConexion('inactiva'); // al mandar otro mensaje se vuelve a abrir
        if (e.code === CIERRE_RECARGAR) { despachar({ tipo: 'reiniciar' }); ultimoSeq.current = 0; empezarCarga(); }
        setConexion('reconectando');
        // Espera creciente con tope: si el servidor se cae no se lo bombardea.
        temporizador = setTimeout(() => { if (vivo) cargar(); }, Math.min(500 * 2 ** intento++, 8000));
      };
    });
    conectarRef.current = conectar;

    // cargar trae lo que haya (historial o memoria del claude vivo) y, si claude corre, se engancha a lo que sigue.
    const cargar = () => api.conversacion(sid)
      .then((h) => {
        if (!vivo) return;
        despachar({ tipo: 'lote', evs: h.eventos });
        if (h.eventos.length) ultimoSeq.current = Math.max(ultimoSeq.current, h.eventos[h.eventos.length - 1].seq);
        if (h.viva) { empezarCarga(); return conectar(); }
        terminarCarga();
        setConexion('inactiva');
      })
      .catch((e: Error) => { if (vivo) { terminarCarga(); setError(e.message); setConexion('error'); } });
    cargar();

    return () => { vivo = false; clearTimeout(temporizador); clearTimeout(calma); clearTimeout(tope); cancelAnimationFrame(cuadro); ws.current?.close(); ws.current = null; };
  }, [sid]);

  // Mandar con claude apagado lo arranca (retoma la conversación con --resume): después hay que engancharse al socket.
  // Se pide todo de nuevo: el claude nuevo numera desde el transcript, que no coincide con la numeración del que se cerró
  // (por inactividad o por un cambio de esfuerzo). Seguir «desde el último seq» perdería lo nuevo.
  const enviar = useCallback(async (texto: string, imagenes: string[] = []): Promise<boolean> => {
    setError('');
    try {
      await api.enviar(sid, texto, imagenes);
      if (ws.current?.readyState !== WebSocket.OPEN) { setConexion('conectando'); await conectarRef.current(true); }
      return true;
    } catch (e) {
      setError((e as Error).message);
      return false;
    }
  }, [sid]);

  const interrumpir = useCallback(() => { api.interrumpir(sid).catch((e: Error) => setError(e.message)); }, [sid]);

  return { estado, conexion, error, cargando, enviar, interrumpir };
}
