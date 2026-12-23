import { useEffect, useRef, useState } from 'react';
import { api } from './api';

// Menú de permisos de la caja (como en Orca). Cambia el modo de claude en caliente, aun con un turno abierto: sirve para
// «dejá de preguntarme» en medio del trabajo. Queda guardado en la sesión.
const MODOS = [
  { valor: 'default', nombre: 'Pedir aprobación', desc: 'Claude pregunta antes de editar o correr comandos.',
    icono: <path d="M18 11V6a2 2 0 0 0-4 0M14 10V4a2 2 0 0 0-4 0v2M10 10.5V6a2 2 0 0 0-4 0v8a8 8 0 0 0 16 0v-3a2 2 0 0 0-4 0" /> },
  { valor: 'acceptEdits', nombre: 'Aceptar ediciones', desc: 'Edita archivos de la carpeta sin preguntar; los comandos sí preguntan.',
    icono: <><path d="M12 20h9" /><path d="M16.5 3.5a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4z" /></> },
  { valor: 'auto', nombre: 'Aprobar por mí', desc: 'Un clasificador aprueba lo seguro y frena lo riesgoso.',
    icono: <><path d="M12 3l8 3v6c0 5-3.5 8-8 9-4.5-1-8-4-8-9V6z" /><path d="M9 12l2 2 4-4" /></> },
  { valor: 'bypassPermissions', nombre: 'Acceso total', desc: 'No pregunta nada: edita, borra y ejecuta. Solo en carpetas de confianza.',
    icono: <><path d="M12 3l8 3v6c0 5-3.5 8-8 9-4.5-1-8-4-8-9V6z" /><path d="M12 8v5M12 16v.01" /></>, peligro: true },
];

const Icono = ({ children }: { children: React.ReactNode }) => <svg viewBox="0 0 24 24" aria-hidden="true">{children}</svg>;

export function MenuPermisos({ sid, modo, avisar }: { sid: string; modo: string; avisar: (m: string) => void }) {
  const [abierto, setAbierto] = useState(false);
  const [pendiente, setPendiente] = useState<string | null>(null);
  const caja = useRef<HTMLDivElement>(null);
  useEffect(() => setPendiente(null), [modo]);
  // Sin modo elegido («»), claude arranca en automático (como en la terminal): eso es lo que se marca.
  const vigente = pendiente ?? (modo || 'auto');
  const actual = MODOS.find((m) => m.valor === vigente) ?? MODOS[0];

  // Se cierra con Esc o con un clic afuera.
  useEffect(() => {
    if (!abierto) return;
    const afuera = (e: MouseEvent) => { if (!caja.current?.contains(e.target as Node)) setAbierto(false); };
    const esc = (e: KeyboardEvent) => { if (e.key === 'Escape') { e.stopPropagation(); setAbierto(false); } };
    addEventListener('mousedown', afuera);
    addEventListener('keydown', esc, true);
    return () => { removeEventListener('mousedown', afuera); removeEventListener('keydown', esc, true); };
  }, [abierto]);

  const elegir = async (valor: string) => {
    setAbierto(false);
    if (valor === vigente) return;
    setPendiente(valor);
    try {
      await api.ajustes(sid, { permMode: valor });
      avisar('');
    } catch (e) {
      setPendiente(null);
      avisar('No se pudo cambiar el modo de permisos: ' + (e as Error).message);
    }
  };

  return (
    <div className="cc-permisos" ref={caja}>
      <button type="button" className={'cc-icono cc-permisos-boton' + (actual.valor !== 'default' ? ' cc-permisos-activo' : '') + (actual.peligro ? ' cc-peligro' : '')}
        aria-haspopup="menu" aria-expanded={abierto} title={`Permisos: ${actual.nombre}`} aria-label={`Permisos: ${actual.nombre}`}
        onClick={() => setAbierto((a) => !a)}>
        <Icono>{actual.icono}</Icono>
        {actual.valor !== 'default' && <span>{actual.nombre}</span>}
      </button>
      {abierto && (
        <div className="cc-menu" role="menu" aria-label="Modo de permisos">
          {MODOS.map((m) => (
            <button key={m.valor} type="button" role="menuitemradio" aria-checked={m.valor === actual.valor}
              className={'cc-menu-item' + (m.valor === actual.valor ? ' cc-menu-on' : '') + (m.peligro ? ' cc-peligro' : '')}
              onClick={() => elegir(m.valor)} autoFocus={m.valor === actual.valor}>
              <Icono>{m.icono}</Icono>
              <span><b>{m.nombre}</b><small>{m.desc}</small></span>
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
