import { useEffect, useRef, useState } from 'react';
import { api, type UsoContexto } from './api';

// Aro de uso del contexto (como en Orca): se llena según cuánto de la ventana ocupa la conversación. Se calcula con lo que
// claude ya manda en cada respuesta, sin pedir nada aparte. Al tocarlo se pide el desglose de /context.

const NOMBRES: Record<string, string> = {
  'System prompt': 'Prompt de sistema', 'System tools': 'Herramientas', 'MCP server instructions': 'Instrucciones de MCP', 'MCP tools': 'Herramientas MCP',
  'Custom agents': 'Agentes', 'Memory files': 'Memoria (CLAUDE.md)', Skills: 'Skills', Messages: 'Mensajes', 'Autocompact buffer': 'Reserva para compactar',
  'Free space': 'Libre', 'MCP tools (deferred)': 'Herramientas MCP', 'System tools (deferred)': 'Herramientas del sistema',
};
const nombre = (n: string) => NOMBRES[n] ?? n;
const k = (n: number) => n >= 1e6 ? (n / 1e6).toFixed(n % 1e6 ? 1 : 0) + 'M' : n >= 1000 ? (n / 1000).toFixed(1).replace(/\.0$/, '') + 'k' : String(n);

export function AroContexto({ sid, usados, ventana }: { sid: string; usados: number; ventana: number }) {
  const [abierto, setAbierto] = useState(false);
  const [det, setDet] = useState<UsoContexto | null>(null);
  const [error, setError] = useState('');
  const caja = useRef<HTMLDivElement>(null);
  // El tope que importa es el de /context: la ventana o, si es menor, el punto en el que claude compacta (400k con una ventana
  // de 1M). El result solo trae la ventana entera: el tope real se pide una vez, cuando aparece el aro.
  const [tope, setTope] = useState(0);
  const pedido = useRef(false);
  useEffect(() => {
    if (!usados || pedido.current) return;
    pedido.current = true;
    api.contexto(sid).then((d) => { setTope(d.maxTokens); setDet(d); }).catch(() => { pedido.current = false; });
  }, [sid, usados]);

  useEffect(() => {
    if (!abierto) return;
    const afuera = (e: MouseEvent) => { if (!caja.current?.contains(e.target as Node)) setAbierto(false); };
    const esc = (e: KeyboardEvent) => { if (e.key === 'Escape') { e.stopPropagation(); setAbierto(false); } };
    addEventListener('mousedown', afuera);
    addEventListener('keydown', esc, true);
    return () => { removeEventListener('mousedown', afuera); removeEventListener('keydown', esc, true); };
  }, [abierto]);

  const max = tope || ventana;
  if (!usados || !max) return null; // hasta la primera respuesta no hay dato
  const pct = Math.min(100, Math.round((usados / max) * 100));
  const nivel = pct >= 85 ? ' cc-aro-alto' : pct >= 60 ? ' cc-aro-medio' : '';
  const r = 7, l = 2 * Math.PI * r;

  const abrir = async () => {
    if (abierto) return setAbierto(false);
    setAbierto(true);
    setError('');
    try { setDet(await api.contexto(sid)); } catch (e) { setError((e as Error).message); }
  };

  const usadas = det?.categories.filter((c) => c.kind !== 'deferred') ?? [];
  const diferidas = det?.categories.filter((c) => c.kind === 'deferred') ?? [];
  const total = det?.maxTokens || max;

  return (
    <div className="cc-uso" ref={caja}>
      <button type="button" className={'cc-icono cc-aro' + nivel} onClick={abrir} aria-expanded={abierto}
        title={`Contexto: ${pct}% usado (${k(usados)} de ${k(max)})`} aria-label={`Contexto: ${pct}% usado`}>
        <svg viewBox="0 0 20 20" aria-hidden="true">
          <circle cx="10" cy="10" r={r} className="cc-aro-fondo" />
          <circle cx="10" cy="10" r={r} className="cc-aro-lleno" strokeDasharray={`${(pct / 100) * l} ${l}`} transform="rotate(-90 10 10)" />
        </svg>
      </button>
      {abierto && (
        <div className="cc-uso-panel" role="dialog" aria-label="Uso del contexto">
          <div className="cc-uso-cab"><b>Contexto</b><span>{k(det?.totalTokens ?? usados)}/{k(total)}</span></div>
          <div className="cc-uso-barra"><i style={{ width: `${det ? Math.min(100, det.percentage) : pct}%` }} /></div>
          {error && <p className="cc-uso-nota">{error}</p>}
          {!det && !error && <p className="cc-uso-nota">Calculando el detalle…</p>}
          {usadas.length > 0 && (
            <ul>{usadas.map((c) => <li key={c.name}><span>{nombre(c.name)}</span><span>{((c.tokens / total) * 100).toFixed(1)}%</span></li>)}</ul>
          )}
          {diferidas.length > 0 && <>
            <p className="cc-uso-nota">Se cargan cuando hacen falta: no cuentan en el total.</p>
            <ul className="cc-uso-dif">{diferidas.map((c) => <li key={c.name}><span>{nombre(c.name)}</span><span>{k(c.tokens)}</span></li>)}</ul>
          </>}
        </div>
      )}
    </div>
  );
}
