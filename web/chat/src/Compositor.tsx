import { useEffect, useRef, useState, type ReactNode } from 'react';
import { api, type Comando } from './api';

interface Props {
  sid: string;
  deshabilitado: boolean;
  trabajando: boolean;
  alEnviar: (texto: string, imagenes: string[]) => Promise<boolean>;
  alInterrumpir: () => void;
  pie?: ReactNode; // modelo y esfuerzo, a la derecha del pie (como en Orca)
  acciones?: ReactNode; // a la izquierda, después del «+»: el menú de permisos
}

// Imagen adjunta todavía no mandada: el nombre del archivo en el servidor y una URL local para la miniatura.
interface Adjunto { nombre: string; url: string; n: number }
const TIPOS_IMAGEN = 'image/png,image/jpeg,image/gif,image/webp';

// Caja del mensaje. Enter manda y Shift+Enter baja de línea. Una imagen (pegada, arrastrada o con el «+») se guarda en el
// servidor, se muestra como miniatura y deja «[Imagen #1]» en el texto, como Orca: al mandar va dentro del mensaje, no como
// ruta. El micrófono dicta con lo elegido en Ajustes › Voz y deja el texto en la caja para revisarlo: nada se manda sin que lo
// veas, la misma regla que el dictado en la terminal.
export function Compositor({ sid, deshabilitado, trabajando, alEnviar, alInterrumpir, pie, acciones }: Props) {
  const [texto, setTexto] = useState('');
  const [aviso, setAviso] = useState('');
  const [adjuntos, setAdjuntos] = useState<Adjunto[]>([]);
  const contador = useRef(0);
  const archivo = useRef<HTMLInputElement>(null);
  const caja = useRef<HTMLTextAreaElement>(null);
  const medidor = useRef<HTMLSpanElement>(null);
  // El texto dictado se suma con un espacio si lo anterior no termina en uno.
  const dictado = (t: string) => {
    const antes = caja.current ? caja.current.value.slice(0, caja.current.selectionStart) : texto;
    insertar((antes && !/\s$/.test(antes) ? ' ' : '') + t);
  };
  const barra = useBarra(sid, texto);
  const mic = useMicrofono(dictado, setAviso, (v) => medidor.current?.style.setProperty('--nivel', String(v)));

  // La caja crece con el texto hasta un tope; después scrollea.
  useEffect(() => {
    const el = caja.current;
    if (!el) return;
    el.style.height = 'auto';
    el.style.height = Math.min(el.scrollHeight, 240) + 'px';
  }, [texto]);

  const insertar = (t: string) => {
    const el = caja.current;
    if (!el) return setTexto((v) => (v ? v + ' ' : '') + t);
    const a = el.selectionStart, b = el.selectionEnd;
    setTexto((v) => v.slice(0, a) + t + v.slice(b));
    requestAnimationFrame(() => { el.focus(); el.selectionStart = el.selectionEnd = a + t.length; });
  };

  const puede = !deshabilitado && (texto.trim() !== '' || adjuntos.length > 0);
  // Enter mientras se dicta: primero termina la grabación y se espera lo que falta transcribir; el envío sale cuando el
  // dictado queda apagado (el efecto de abajo). Si no, lo que se dijera después caería en la caja vacía.
  const [mandarAlTerminar, setMandarAlTerminar] = useState(false);
  useEffect(() => {
    if (mandarAlTerminar && mic.estado === 'apagado') { setMandarAlTerminar(false); enviar(); }
  }, [mandarAlTerminar, mic.estado]); // eslint-disable-line react-hooks/exhaustive-deps
  const enviar = async () => {
    if (mic.estado !== 'apagado') {
      if (mic.estado === 'grabando') mic.alternar();
      setMandarAlTerminar(true);
      return;
    }
    if (!puede) return;
    const t = texto.trim(), van = adjuntos;
    setTexto('');
    setAdjuntos([]);
    if (await alEnviar(t, van.map((a) => a.nombre))) {
      van.forEach((a) => URL.revokeObjectURL(a.url));
      contador.current = 0;
    } else { // si no salió, el texto y las imágenes vuelven a la caja para no perderlos
      setTexto(t);
      setAdjuntos(van);
    }
  };

  const subir = async (imgs: File[]) => {
    if (!imgs.length) return;
    setAviso(imgs.length > 1 ? 'Guardando las imágenes…' : 'Guardando la imagen…');
    for (const img of imgs) {
      try {
        const ruta = await api.imagen(sid, img);
        const n = ++contador.current;
        setAdjuntos((l) => [...l, { nombre: ruta.split(/[\\/]/).pop() ?? ruta, url: URL.createObjectURL(img), n }]);
        insertar(`[Imagen #${n}] `);
      } catch (err) {
        setAviso('No se pudo guardar la imagen: ' + (err as Error).message);
        return;
      }
    }
    setAviso('');
  };
  const imagenes = (items: Iterable<File>) => Array.from(items).filter((f) => TIPOS_IMAGEN.includes(f.type));

  // Soltar archivos vale en todo el chat, no solo sobre la caja: soltarlos sobre la conversación no hacía nada. Una imagen se
  // adjunta como al pegarla; cualquier otro archivo deja su ruta en el texto (solo si algo que envuelve a la página la
  // ofrece: un navegador no la dice) y claude lo lee de ahí.
  const soltar = useRef<(files: File[]) => void>(() => {});
  soltar.current = (files) => {
    const imgs = imagenes(files);
    const rutas: string[] = [], sinRuta: string[] = [];
    for (const f of files) {
      if (imgs.includes(f)) continue;
      const r = window.cmEscritorio?.rutaDe(f) ?? '';
      if (r) rutas.push(/\s/.test(r) ? `"${r}"` : r);
      else sinRuta.push(f.name);
    }
    if (rutas.length) insertar(rutas.join(' ') + ' ');
    if (imgs.length) subir(imgs);
    if (sinRuta.length) setAviso(`No se pudo adjuntar ${sinRuta.join(', ')}: soltar archivos que no son imágenes necesita la ventana de escritorio`);
  };
  useEffect(() => {
    const zona = caja.current?.closest('.cc');
    if (!zona) return;
    const conArchivos = (e: DragEvent) => !!e.dataTransfer && Array.from(e.dataTransfer.types).includes('Files');
    const sobre = (e: Event) => { const d = e as DragEvent; if (conArchivos(d)) { d.preventDefault(); d.dataTransfer!.dropEffect = 'copy'; } };
    const cae = (e: Event) => {
      const d = e as DragEvent;
      if (!conArchivos(d)) return;
      d.preventDefault();
      soltar.current(Array.from(d.dataTransfer!.files));
    };
    zona.addEventListener('dragover', sobre);
    zona.addEventListener('drop', cae);
    return () => { zona.removeEventListener('dragover', sobre); zona.removeEventListener('drop', cae); };
  }, []);

  const pegar = (e: React.ClipboardEvent) => {
    const imgs = imagenes(Array.from(e.clipboardData.items).map((i) => i.getAsFile()).filter((f): f is File => !!f));
    if (!imgs.length) return;
    e.preventDefault();
    subir(imgs);
  };

  const quitar = (a: Adjunto) => {
    URL.revokeObjectURL(a.url);
    setAdjuntos((l) => l.filter((x) => x !== a));
    setTexto((t) => t.replace(`[Imagen #${a.n}] `, '').replace(`[Imagen #${a.n}]`, ''));
  };

  return (
    <div className="cc-compositor">
      {adjuntos.length > 0 && (
        <div className="cc-adjuntos">
          {adjuntos.map((a) => (
            <div key={a.n} className="cc-adjunto">
              <img src={a.url} alt={`Imagen #${a.n}`} />
              <span className="cc-adjunto-n">#{a.n}</span>
              <button type="button" className="cc-adjunto-x" onClick={() => quitar(a)} aria-label={`Quitar la imagen #${a.n}`} title="Quitar">
                <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6 6l12 12M18 6L6 18" /></svg>
              </button>
            </div>
          ))}
        </div>
      )}
      {barra.abierta && <ListaBarra barra={barra} alElegir={(c) => { setTexto('/' + c.name + ' '); caja.current?.focus(); }} />}
      <textarea
        ref={caja}
        rows={1}
        value={texto}
        placeholder="Escribile a Claude…"
        aria-label="Mensaje para Claude"
        onChange={(e) => setTexto(e.target.value)}
        onPaste={pegar}
        onKeyDown={(e) => {
          if (barra.tecla(e, (c) => { setTexto('/' + c.name + ' '); })) return;
          if (e.key === 'Enter' && !e.shiftKey && !e.nativeEvent.isComposing) { e.preventDefault(); enviar(); }
          if (e.key === 'Escape' && trabajando) { e.preventDefault(); alInterrumpir(); }
        }}
      />
      {aviso && <p className="cc-aviso" role="status">{aviso}</p>}
      {mic.estado !== 'apagado' && (
        <div className="cc-dictado" role="status">
          {mic.estado === 'grabando'
            ? <><span className="cc-dictado-punto" aria-hidden="true" /><span>Grabando</span><span className="cc-mono">{reloj(mic.segundos)}</span>
                <span ref={medidor} className="cc-dictado-nivel" aria-hidden="true"><i /><i /><i /><i /><i /></span></>
            : <span>{mandarAlTerminar ? 'Se manda al terminar de transcribir…' : 'Transcribiendo el final…'}</span>}
          {mic.estado === 'grabando' && mic.pendientes > 0 && <span className="cc-dictado-nota">transcribiendo…</span>}
          <span className="cc-dictado-hueco" />
          <button type="button" className="cc-dictado-boton" onClick={() => { setMandarAlTerminar(false); mic.cancelar(); }} title="Cancelar: descarta el audio que falta transcribir">Cancelar</button>
          {mic.estado === 'grabando' && <button type="button" className="cc-dictado-boton cc-dictado-listo" onClick={mic.alternar}>Listo</button>}
        </div>
      )}
      <div className="cc-compositor-pie">
        <button type="button" className="cc-icono" onClick={() => archivo.current?.click()} title="Adjuntar imágenes" aria-label="Adjuntar imágenes">
          <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 5v14M5 12h14" /></svg>
        </button>
        <input ref={archivo} type="file" accept={TIPOS_IMAGEN} multiple hidden
          onChange={(e) => { subir(imagenes(e.target.files ?? [])); e.target.value = ''; }} />
        {acciones}
        <div className="cc-chips">{pie}</div>
        <button type="button" className={`cc-icono${mic.estado === 'grabando' ? ' cc-mic-on' : ''}`} onClick={mic.alternar}
          disabled={mic.estado === 'transcribiendo'} aria-pressed={mic.estado === 'grabando'}
          title={mic.estado === 'grabando' ? 'Terminar de dictar' : mic.estado === 'transcribiendo' ? 'Transcribiendo…' : 'Dictar (Ajustes › Voz)'}
          aria-label={mic.estado === 'grabando' ? 'Terminar de dictar' : 'Dictar'}>
          <svg viewBox="0 0 24 24" aria-hidden="true"><rect x="9" y="3" width="6" height="11" rx="3" /><path d="M5 11a7 7 0 0 0 14 0M12 18v3" /></svg>
        </button>
        {/* Botón redondo como en Orca: flecha para mandar, cuadrado para parar. El nombre va en aria-label y title. */}
        {trabajando
          ? <button type="button" className="cc-enviar cc-parar" onClick={alInterrumpir} title="Parar el turno (Esc)" aria-label="Parar">
              <svg viewBox="0 0 24 24" aria-hidden="true"><rect x="7" y="7" width="10" height="10" rx="2" /></svg>
            </button>
          : <button type="button" className="cc-enviar" onClick={enviar} disabled={!puede && mic.estado === 'apagado'} title="Mandar (Enter)" aria-label="Mandar">
              <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 19V5M6 11l6-6 6 6" /></svg>
            </button>}
      </div>
    </div>
  );
}

type EstadoMic = 'apagado' | 'grabando' | 'transcribiendo';

// Corte por pausas: un tramo se cierra cuando, después de hablar, hay PAUSA_MS de silencio (o al llegar a TRAMO_MAX_MS).
// Se corta en las pausas y no cada N segundos para no partir una palabra al medio, que Whisper transcribe mal.
const PAUSA_MS = 800;
const TRAMO_MIN_MS = 1000;
const TRAMO_MAX_MS = 25000;

// useMicrofono graba y transcribe por tramos: cada tramo se manda a transcribir apenas se cierra y su texto entra en la caja
// mientras seguís hablando. Los tramos se transcriben de a uno y en orden (una cola de promesas), así el texto no se
// desordena. «nivel» es un callback que recibe el volumen (0 a 1) para pintar el medidor sin re-renderizar todo.
function useMicrofono(alTexto: (t: string) => void, avisar: (m: string) => void, nivel: (v: number) => void) {
  const [estado, setEstado] = useState<EstadoMic>('apagado');
  const [segundos, setSegundos] = useState(0);
  const [pendientes, setPendientes] = useState(0);
  const texto = useRef(alTexto); texto.current = alTexto;
  const medir = useRef(nivel); medir.current = nivel;
  const g = useRef<{ stream: MediaStream; ctx: AudioContext; rec: MediaRecorder | null; timer: number; reloj: number; cancelado: boolean;
    cola: Promise<void>; enCola: number } | null>(null);

  const limpiar = () => {
    const x = g.current;
    if (!x) return;
    clearInterval(x.timer); clearInterval(x.reloj);
    x.stream.getTracks().forEach((t) => t.stop());
    x.ctx.close().catch(() => {});
    medir.current(0);
  };
  useEffect(() => () => { if (g.current) { g.current.cancelado = true; limpiar(); } }, []);

  // Un tramo es un MediaRecorder propio: así cada pedazo es un archivo completo (con su cabecera) que Whisper puede leer solo.
  const tramo = (x: NonNullable<typeof g.current>, conVoz: () => boolean) => {
    const r = new MediaRecorder(x.stream);
    const partes: Blob[] = [];
    r.ondataavailable = (e) => { if (e.data.size) partes.push(e.data); };
    r.onstop = () => {
      if (x.cancelado || !conVoz() || !partes.length) return terminarSiVacio(x);
      const audio = new Blob(partes, { type: r.mimeType || 'audio/webm' });
      x.enCola++; setPendientes(x.enCola);
      x.cola = x.cola.then(async () => {
        try {
          const t = x.cancelado ? '' : await api.transcribir(audio);
          if (t && !x.cancelado) texto.current(t);
        } catch (e) {
          if (!x.cancelado) avisar('No se pudo transcribir: ' + (e as Error).message);
        }
        x.enCola--; setPendientes(x.enCola);
        terminarSiVacio(x);
      });
    };
    r.start();
    return r;
  };
  // Después de «Listo», el dictado termina cuando la cola queda vacía.
  const terminarSiVacio = (x: NonNullable<typeof g.current>) => {
    if (g.current !== x || x.rec || x.enCola) return;
    g.current = null;
    setEstado('apagado');
  };

  const empezar = async () => {
    let stream: MediaStream;
    try {
      stream = await navigator.mediaDevices.getUserMedia({ audio: true });
    } catch (e) {
      avisar('No hay acceso al micrófono: ' + (e as Error).message);
      return;
    }
    const ctx = new AudioContext();
    const analizador = ctx.createAnalyser();
    analizador.fftSize = 1024;
    ctx.createMediaStreamSource(stream).connect(analizador);
    const muestras = new Float32Array(analizador.fftSize);
    const x = { stream, ctx, rec: null as MediaRecorder | null, timer: 0, reloj: 0, cancelado: false, cola: Promise.resolve(), enCola: 0 };
    g.current = x;

    // Detección de voz simple: el volumen (RMS) contra un piso de ruido que se adapta lento al ambiente.
    let ruido = 0.01, hablo = false, ultimaVoz = 0, inicio = performance.now();
    const nuevo = () => { hablo = false; inicio = performance.now(); const h = { v: false }; x.rec = tramo(x, () => h.v); return h; };
    let actual = nuevo();
    x.timer = window.setInterval(() => {
      analizador.getFloatTimeDomainData(muestras);
      let suma = 0;
      for (const m of muestras) suma += m * m;
      const rms = Math.sqrt(suma / muestras.length);
      const umbral = Math.max(0.015, ruido * 2.5);
      const ahora = performance.now();
      if (rms > umbral) { hablo = true; actual.v = true; ultimaVoz = ahora; } else ruido = ruido * 0.95 + rms * 0.05;
      medir.current(Math.min(1, Math.sqrt(rms / 0.12))); // raíz: la voz baja también mueve el medidor
      const dura = ahora - inicio;
      if ((hablo && ahora - ultimaVoz > PAUSA_MS && dura > TRAMO_MIN_MS) || dura > TRAMO_MAX_MS) {
        x.rec?.stop();
        actual = nuevo();
      }
    }, 50);
    const t0 = Date.now();
    setSegundos(0);
    x.reloj = window.setInterval(() => setSegundos(Math.floor((Date.now() - t0) / 1000)), 500);
    api.precalentar(); // el modelo local carga mientras hablás
    avisar('');
    setEstado('grabando');
  };

  // Listo: cierra el último tramo y espera que la cola termine. Lo ya transcripto queda en la caja.
  const terminar = () => {
    const x = g.current;
    if (!x || !x.rec) return;
    const r = x.rec;
    x.rec = null;
    setEstado('transcribiendo');
    r.stop(); // antes de cortar las pistas: sin pistas el grabador se para solo y este stop() tiraría InvalidStateError
    limpiar();
  };
  // Cancelar: corta y descarta el audio que falta transcribir. El texto que ya entró en la caja queda (se borra a mano).
  const cancelar = () => {
    const x = g.current;
    if (!x) return;
    x.cancelado = true;
    if (x.rec?.state === 'recording') x.rec.stop();
    limpiar();
    g.current = null;
    setPendientes(0);
    setEstado('apagado');
  };
  return { estado, segundos, pendientes, alternar: () => (g.current ? terminar() : empezar()), cancelar };
}

const reloj = (s: number) => `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`;

// Buscador de comandos de barra (como en Orca): con «/» al principio de la caja, y mientras no haya un espacio, se listan las
// skills y comandos que tiene claude, filtrados por lo escrito. La lista se pide una vez por sesión (initialize de claude).
function useBarra(sid: string, texto: string) {
  const [comandos, setComandos] = useState<Comando[] | null>(null);
  const [error, setError] = useState('');
  const [sel, setSel] = useState(0);
  const [cerradaEn, setCerradaEn] = useState<string | null>(null); // Esc la cierra hasta que cambie el texto
  const m = /^\/(\S*)$/.exec(texto);
  const abierta = !!m && cerradaEn !== texto;
  const filtro = (m?.[1] ?? '').toLowerCase();

  useEffect(() => { setComandos(null); setError(''); }, [sid]);
  useEffect(() => {
    if (!abierta || comandos || error) return;
    api.comandos(sid).then(setComandos, (e: Error) => setError(e.message));
  }, [abierta, comandos, error, sid]);
  useEffect(() => setSel(0), [filtro]);

  // Primero los que empiezan con lo escrito, después los que lo contienen en el nombre y, desde 3 letras, en la descripción
  // (con menos, casi todas las descripciones coinciden y la lista se llena de ruido).
  const lista = (comandos ?? [])
    .map((c) => ({ c, n: c.name.toLowerCase().startsWith(filtro) ? 0 : c.name.toLowerCase().includes(filtro) ? 1 : filtro.length >= 3 && c.description.toLowerCase().includes(filtro) ? 2 : 3 }))
    .filter((x) => x.n < 3).sort((a, b) => a.n - b.n || a.c.name.localeCompare(b.c.name)).slice(0, 60).map((x) => x.c);

  // tecla maneja el teclado de la caja mientras la lista está abierta; devuelve true si la tecla era para la lista.
  const tecla = (e: React.KeyboardEvent, elegir: (c: Comando) => void) => {
    if (!abierta) return false;
    if (e.key === 'Escape') { e.preventDefault(); setCerradaEn(texto); return true; }
    if (!lista.length) return false;
    if (e.key === 'ArrowDown') setSel((i) => (i + 1) % lista.length);
    else if (e.key === 'ArrowUp') setSel((i) => (i - 1 + lista.length) % lista.length);
    else if ((e.key === 'Enter' && !e.shiftKey) || e.key === 'Tab') elegir(lista[Math.min(sel, lista.length - 1)]);
    else return false;
    e.preventDefault();
    return true;
  };
  return { abierta, cargando: !comandos && !error, error, lista, sel, setSel, tecla };
}

function ListaBarra({ barra, alElegir }: { barra: ReturnType<typeof useBarra>; alElegir: (c: Comando) => void }) {
  const lista = useRef<HTMLDivElement>(null);
  useEffect(() => { lista.current?.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: 'nearest' }); }, [barra.sel]);
  return (
    <div className="cc-barra" role="listbox" aria-label="Comandos y skills" ref={lista}>
      {barra.error && <p className="cc-barra-nota">{barra.error}</p>}
      {barra.cargando && <p className="cc-barra-nota">Cargando los comandos…</p>}
      {!barra.cargando && !barra.error && !barra.lista.length && <p className="cc-barra-nota">Ningún comando coincide.</p>}
      {barra.lista.map((c, i) => (
        <button key={c.name} type="button" role="option" aria-selected={i === barra.sel} className={'cc-barra-item' + (i === barra.sel ? ' cc-barra-sel' : '')}
          onMouseEnter={() => barra.setSel(i)} onMouseDown={(e) => e.preventDefault()} onClick={() => alElegir(c)}>
          <span className="cc-barra-nombre">/{c.name}{c.args && <i> {c.args}</i>}</span>
          {c.origin && <span className="cc-barra-origen">{c.origin}</span>}
          <span className="cc-barra-desc">{c.description}</span>
        </button>
      ))}
    </div>
  );
}
