import type { Bloque } from './reductor';

function parsear(json: string): Record<string, any> {
  try {
    const v = JSON.parse(json);
    return v && typeof v === 'object' ? v : {};
  } catch {
    return {}; // mientras el JSON llega a pedazos todavía no se puede parsear
  }
}

/** Resumen de una línea de lo que hace la herramienta. */
export function resumen(nombre: string, input: Record<string, any>): string {
  switch (nombre) {
    case 'Bash':
      return String(input.command ?? '');
    case 'Read':
    case 'Write':
    case 'Edit':
      return String(input.file_path ?? '');
    case 'Grep':
    case 'Glob':
      return String(input.pattern ?? '');
    default:
      return Object.keys(input).length ? JSON.stringify(input).slice(0, 120) : '';
  }
}

/** Diff simple de un Edit: las líneas viejas en rojo y las nuevas en verde. */
export function Diff({ viejo, nuevo }: { viejo: string; nuevo: string }) {
  const lineas = [
    ...(viejo === '' ? [] : viejo.split('\n').map((t) => ({ signo: '-', t }))), // un archivo nuevo no tiene líneas viejas
    ...nuevo.split('\n').map((t) => ({ signo: '+', t })),
  ];
  return (
    <div className="diff" role="group" aria-label="Cambio propuesto">
      {lineas.map((l, i) => (
        <div key={i} className={l.signo === '-' ? 'diff-menos' : 'diff-mas'}>
          <span aria-hidden="true">{l.signo} </span>
          {l.t}
        </div>
      ))}
    </div>
  );
}

export function DetalleInput({ nombre, input }: { nombre: string; input: Record<string, any> }) {
  if (nombre === 'Edit' && typeof input.old_string === 'string') return <Diff viejo={input.old_string} nuevo={String(input.new_string ?? '')} />;
  if (nombre === 'Write' && typeof input.content === 'string') return <Diff viejo="" nuevo={input.content} />;
  if (nombre === 'Bash') return <pre className="codigo">$ {String(input.command ?? '')}</pre>;
  return <pre className="codigo">{JSON.stringify(input, null, 2)}</pre>;
}

interface Props {
  bloque: Bloque;
  resultado?: Bloque;
}

export function TarjetaHerramienta({ bloque, resultado }: Props) {
  const input = parsear(bloque.json);
  const pendiente = !resultado;
  return (
    <details className="herramienta">
      <summary>
        <span className="herramienta-nombre">{bloque.nombre}</span>
        <span className="herramienta-resumen">{resumen(bloque.nombre, input)}</span>
        {pendiente ? <span className="herramienta-estado">en curso…</span> : resultado.esError ? <span className="herramienta-estado herramienta-error">falló</span> : null}
      </summary>
      <DetalleInput nombre={bloque.nombre} input={input} />
      {resultado && <pre className="codigo codigo-salida">{resultado.texto || '(sin salida)'}</pre>}
    </details>
  );
}
