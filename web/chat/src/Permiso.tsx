import { useState } from 'react';
import { api, type Pedido } from './api';
import { DetalleInput } from './Herramienta';
import { reglasDeProyecto } from './reductor';

// Títulos como en la maqueta: dicen qué quiere hacer, no el nombre técnico de la herramienta.
const TITULO: Record<string, string> = {
  Bash: 'Claude quiere ejecutar un comando',
  Edit: 'Claude quiere editar un archivo',
  MultiEdit: 'Claude quiere editar un archivo',
  Write: 'Claude quiere escribir un archivo',
  NotebookEdit: 'Claude quiere editar un notebook',
  WebFetch: 'Claude quiere abrir una página',
};

interface Props {
  pedido: Pedido;
  alResolver: (id: string) => void;
}

// Fija encima de la caja de mensaje y no dentro del hilo: no se pierde al subir el scroll. El pedido es el mismo que ve el
// celular (hook PermissionRequest): se puede contestar desde cualquiera de los dos.
export function TarjetaPermiso({ pedido, alResolver }: Props) {
  const [resolviendo, setResolviendo] = useState(false);
  const [error, setError] = useState('');
  const reglas = reglasDeProyecto(pedido.project);
  const decidir = async (decision: 'allow' | 'deny', extra: { always?: boolean; answers?: Record<string, string> } = {}) => {
    setResolviendo(true);
    setError('');
    try {
      await api.decidir(pedido.id, decision, extra);
      alResolver(pedido.id);
    } catch (e) {
      setError((e as Error).message);
      setResolviendo(false);
    }
  };
  if (pedido.tool === 'AskUserQuestion') return <Pregunta pedido={pedido} resolviendo={resolviendo} error={error} decidir={decidir} />;
  const desc = typeof pedido.input.description === 'string' ? pedido.input.description : '';
  return (
    <section className="cc-permiso" role="alertdialog" aria-labelledby={`p-${pedido.id}`}>
      <h3 id={`p-${pedido.id}`}>{TITULO[pedido.tool] ?? `Claude pide usar ${pedido.tool}`}</h3>
      <div className="cc-permiso-detalle"><DetalleInput nombre={pedido.tool} input={pedido.input} /></div>
      {desc && <p className="cc-permiso-desc">{desc}</p>}
      {error && <p className="cc-error" role="alert">{error}</p>}
      <div className="cc-permiso-botones">
        <button type="button" className="cc-primario" disabled={resolviendo} onClick={() => decidir('allow')} autoFocus>Permitir</button>
        {reglas.length > 0 && (
          <button type="button" className="cc-boton" disabled={resolviendo} onClick={() => decidir('allow', { always: true })}
            title={`Agrega ${reglas.join(', ')} a .claude/settings.local.json del proyecto: no vuelve a preguntar.`}>
            Siempre en este proyecto <code>{reglas[0]}</code>
          </button>
        )}
        <button type="button" className="cc-boton cc-peligro" disabled={resolviendo} onClick={() => decidir('deny')}>Denegar</button>
      </div>
    </section>
  );
}

interface Opcion { label: string; description?: string }
interface PreguntaClaude { question: string; header?: string; options?: Opcion[] }

// AskUserQuestion: claude pregunta con opciones. La respuesta viaja en el mismo pedido (answers), como desde el celular.
function Pregunta({ pedido, resolviendo, error, decidir }: { pedido: Pedido; resolviendo: boolean; error: string;
  decidir: (d: 'allow' | 'deny', extra?: { answers?: Record<string, string> }) => void }) {
  const preguntas: PreguntaClaude[] = Array.isArray(pedido.input.questions) ? pedido.input.questions : [];
  const [resp, setResp] = useState<Record<string, string>>({});
  const listas = preguntas.length > 0 && preguntas.every((p) => resp[p.question]);
  return (
    <section className="cc-permiso" role="alertdialog" aria-labelledby={`p-${pedido.id}`}>
      <h3 id={`p-${pedido.id}`}>Claude te pregunta</h3>
      {preguntas.map((p) => (
        <fieldset key={p.question} className="cc-pregunta">
          <legend>{p.question}</legend>
          {(p.options ?? []).map((o) => (
            <label key={o.label} className={resp[p.question] === o.label ? 'cc-op cc-op-on' : 'cc-op'}>
              <input type="radio" name={`${pedido.id}-${p.question}`} checked={resp[p.question] === o.label}
                onChange={() => setResp((r) => ({ ...r, [p.question]: o.label }))} />
              <span><b>{o.label}</b>{o.description && <small>{o.description}</small>}</span>
            </label>
          ))}
        </fieldset>
      ))}
      {error && <p className="cc-error" role="alert">{error}</p>}
      <div className="cc-permiso-botones">
        <button type="button" className="cc-primario" disabled={resolviendo || !listas} onClick={() => decidir('allow', { answers: resp })}>Responder</button>
        <button type="button" className="cc-boton" disabled={resolviendo} onClick={() => decidir('deny')}>No responder</button>
      </div>
    </section>
  );
}
