import { useEffect, useRef, useState } from 'react';

// Ruedita de vista del chat (como en Orca): tamaño del texto y ancho de la columna. Se guarda en el navegador y vale para todos
// los chats; un evento propio avisa a los otros chats abiertos en la misma ventana (el evento «storage» solo llega a otras).
// El texto se escala con CSS zoom sobre la columna: escala todo junto (código, tarjetas, márgenes) y no solo la letra.

const ANCHOS = [
  { valor: 'comodo', nombre: 'Cómodo', css: '820px' }, // ~80 caracteres por línea: lo más cómodo para leer
  { valor: 'amplio', nombre: 'Amplio', css: '1100px' },
  { valor: 'completo', nombre: 'Completo', css: 'none' },
] as const;
type Ancho = (typeof ANCHOS)[number]['valor'];

const BASE = 14, MIN = 11, MAX = 22;
const CLAVE_ANCHO = 'cc-ancho', CLAVE_TEXTO = 'cc-texto', EVENTO = 'cc:vista';

const leerAncho = (): Ancho => (ANCHOS.find((a) => a.valor === localStorage.getItem(CLAVE_ANCHO))?.valor ?? 'comodo');
const leerTexto = () => { const n = Number(localStorage.getItem(CLAVE_TEXTO)); return n >= MIN && n <= MAX ? n : BASE; };
const guardar = (clave: string, valor: string) => { localStorage.setItem(clave, valor); dispatchEvent(new Event(EVENTO)); };

// useVista devuelve las variables CSS para la raíz del chat y las acciones. Ctrl+= / Ctrl+- / Ctrl+0 cambian el texto cuando
// el foco o el puntero están en el chat (raiz).
export function useVista(raiz: React.RefObject<HTMLElement | null>) {
  const [ancho, setAncho] = useState<Ancho>(leerAncho);
  const [texto, setTexto] = useState(leerTexto);
  useEffect(() => {
    const releer = () => { setAncho(leerAncho()); setTexto(leerTexto()); };
    addEventListener(EVENTO, releer);
    addEventListener('storage', releer);
    return () => { removeEventListener(EVENTO, releer); removeEventListener('storage', releer); };
  }, []);
  const cambiarTexto = (n: number) => guardar(CLAVE_TEXTO, String(Math.min(MAX, Math.max(MIN, n))));
  const elegirAncho = (a: Ancho) => guardar(CLAVE_ANCHO, a);

  useEffect(() => {
    const el = raiz.current;
    if (!el) return;
    // Puntero adentro: se sigue con enter/leave (:hover no se actualiza si el puntero no se movió después de un cambio).
    let adentro = false;
    const entrar = () => { adentro = true; };
    const salir = () => { adentro = false; };
    el.addEventListener('pointerenter', entrar);
    el.addEventListener('pointerleave', salir);
    const teclas = (e: KeyboardEvent) => {
      if (!(e.ctrlKey || e.metaKey) || e.altKey) return;
      if (!(el.contains(document.activeElement) || adentro)) return;
      const n = leerTexto();
      if (e.key === '+' || e.key === '=') cambiarTexto(n + 1);
      else if (e.key === '-') cambiarTexto(n - 1);
      else if (e.key === '0') cambiarTexto(BASE);
      else return;
      e.preventDefault();
    };
    addEventListener('keydown', teclas);
    return () => {
      removeEventListener('keydown', teclas);
      el.removeEventListener('pointerenter', entrar);
      el.removeEventListener('pointerleave', salir);
    };
  }, [raiz]);

  const estilo = {
    '--cc-ancho': ANCHOS.find((a) => a.valor === ancho)!.css,
    '--cc-zoom': String(texto / BASE),
  } as React.CSSProperties;
  return { ancho, texto, estilo, cambiarTexto, elegirAncho };
}

type Vista = ReturnType<typeof useVista>;

export function MenuVista({ vista }: { vista: Vista }) {
  const [abierto, setAbierto] = useState(false);
  const caja = useRef<HTMLDivElement>(null);
  // Se cierra con Esc o con un clic afuera (igual que el menú de permisos).
  useEffect(() => {
    if (!abierto) return;
    const afuera = (e: MouseEvent) => { if (!caja.current?.contains(e.target as Node)) setAbierto(false); };
    const esc = (e: KeyboardEvent) => { if (e.key === 'Escape') { e.stopPropagation(); setAbierto(false); } };
    addEventListener('mousedown', afuera);
    addEventListener('keydown', esc, true);
    return () => { removeEventListener('mousedown', afuera); removeEventListener('keydown', esc, true); };
  }, [abierto]);

  const accion = (nombre: string, tecla: string, icono: React.ReactNode, hacer: () => void, deshabilitado = false) => (
    <button type="button" role="menuitem" className="cc-vista-item" onClick={hacer} disabled={deshabilitado}>
      <svg viewBox="0 0 24 24" aria-hidden="true">{icono}</svg><span>{nombre}</span><kbd>{tecla}</kbd>
    </button>
  );

  return (
    <div className="cc-vista" ref={caja}>
      <button type="button" className="cc-icono cc-vista-boton" aria-haspopup="menu" aria-expanded={abierto}
        title="Vista del chat: tamaño del texto y ancho" aria-label="Vista del chat" onClick={() => setAbierto((a) => !a)}>
        <svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="3" /><path d="M19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z" /></svg>
      </button>
      {abierto && (
        <div className="cc-vista-menu" role="menu" aria-label="Vista del chat">
          <p className="cc-vista-titulo"><span>Tamaño del texto</span><span className="cc-mono">{vista.texto} px</span></p>
          {accion('Aumentar', 'Ctrl+=', <path d="M12 5v14M5 12h14" />, () => vista.cambiarTexto(vista.texto + 1), vista.texto >= MAX)}
          {accion('Reducir', 'Ctrl+-', <path d="M5 12h14" />, () => vista.cambiarTexto(vista.texto - 1), vista.texto <= MIN)}
          {accion('Restablecer', 'Ctrl+0', <><path d="M3 12a9 9 0 1 0 3-6.7L3 8" /><path d="M3 3v5h5" /></>, () => vista.cambiarTexto(BASE), vista.texto === BASE)}
          <hr />
          <p className="cc-vista-titulo"><span>Ancho</span></p>
          {ANCHOS.map((a) => (
            <button key={a.valor} type="button" role="menuitemradio" aria-checked={a.valor === vista.ancho}
              className={'cc-vista-item' + (a.valor === vista.ancho ? ' cc-menu-on' : '')} onClick={() => vista.elegirAncho(a.valor)}>
              <span className="cc-vista-punto" aria-hidden="true">{a.valor === vista.ancho ? '●' : ''}</span><span>{a.nombre}</span>
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
