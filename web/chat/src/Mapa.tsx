import { useEffect, useState, type RefObject } from 'react';
import { mensajeInterno, type Mensaje, type Turno } from './reductor';

// Mapa de la conversación (como en Orca): una rayita a la derecha por cada mensaje tuyo. Al pasar el mouse (o al enfocarla con
// el teclado) muestra el mensaje y el principio de la respuesta; con clic salta a ese turno. Marca el turno que se está viendo.
// Con menos de dos turnos no aporta nada y no se muestra.

// La vista previa es texto plano: sin las marcas de markdown (**negrita**, `código`, # títulos, > citas).
const plano = (t: string) => t.replace(/[*_`#>]+/g, '').replace(/\s+/g, ' ').trim();
const textoDe = (m?: Mensaje) => plano(m?.bloques.find((b) => b.tipo === 'text' && b.texto.trim())?.texto ?? '');

function respuesta(t: Turno): string {
  for (const m of t.mensajes) if (m.rol === 'asistente') { const x = textoDe(m); if (x) return x; }
  return '';
}

// alIr abre el turno si estaba plegado; el salto se hace después de que se pinte abierto.
export function Mapa({ turnos, hilo, alIr }: { turnos: Turno[]; hilo: RefObject<HTMLDivElement | null>; alIr: (id: number) => void }) {
  const [actual, setActual] = useState<number | null>(null);
  const [vista, setVista] = useState<number | null>(null);
  // Solo los mensajes que escribiste: el resumen de compactación y los avisos de tareas no son puntos de la conversación.
  const propios = turnos.filter((t) => t.mensajes[0]?.rol === 'usuario' && !mensajeInterno(t.mensajes[0]));

  // El turno «actual» es el último cuyo comienzo ya pasó el tercio de arriba del hilo.
  useEffect(() => {
    const el = hilo.current;
    if (!el) return;
    // Medir lee la posición de cada turno: se hace una vez por cuadro, no en cada evento de scroll (con cientos de turnos,
    // medir en cada evento trababa el pintado y el hilo parpadeaba).
    let cuadro = 0;
    const pedir = () => { if (!cuadro) cuadro = requestAnimationFrame(() => { cuadro = 0; medir(); }); };
    const medir = () => {
      const tope = el.getBoundingClientRect().top + el.clientHeight / 3;
      let cual: number | null = null;
      for (const n of el.querySelectorAll<HTMLElement>('[data-turno]')) if (n.getBoundingClientRect().top <= tope) cual = Number(n.dataset.turno);
      setActual(cual);
    };
    medir();
    el.addEventListener('scroll', pedir, { passive: true });
    return () => { el.removeEventListener('scroll', pedir); cancelAnimationFrame(cuadro); };
  }, [hilo, turnos.length]);

  if (propios.length < 2) return null;
  const ir = (id: number) => {
    alIr(id);
    requestAnimationFrame(() => hilo.current?.querySelector(`[data-turno="${id}"]`)?.scrollIntoView({ behavior: 'smooth', block: 'start' }));
  };
  const mostrado = propios.find((t) => t.id === vista);

  return (
    <nav className="cc-mapa" aria-label="Mapa de la conversación" onMouseLeave={() => setVista(null)}>
      {propios.map((t, i) => (
        <button key={t.id} type="button" className={'cc-mapa-raya' + (t.id === actual ? ' cc-mapa-actual' : '')}
          aria-label={`Ir al mensaje ${i + 1}: ${textoDe(t.mensajes[0]).slice(0, 80)}`} aria-current={t.id === actual ? 'true' : undefined}
          onMouseEnter={() => setVista(t.id)} onFocus={() => setVista(t.id)} onBlur={() => setVista(null)} onClick={() => ir(t.id)} />
      ))}
      {mostrado && (
        <div className="cc-mapa-vista" aria-hidden="true">
          <p className="cc-mapa-pregunta">{textoDe(mostrado.mensajes[0])}</p>
          {respuesta(mostrado) && <p className="cc-mapa-respuesta">{respuesta(mostrado)}</p>}
        </div>
      )}
    </nav>
  );
}
