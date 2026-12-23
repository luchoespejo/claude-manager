import { useEffect, useState } from 'react';
import { api, type Modelo } from './api';
import type { Info } from './Conversacion';

const ESFUERZOS = ['low', 'medium', 'high', 'xhigh', 'max'];
export const ESFUERZO: Record<string, string> = { low: 'Bajo', medium: 'Medio', high: 'Alto', xhigh: 'Muy alto', max: 'Máximo' };

// El catálogo de cada cuenta se pide una vez por página: no cambia mientras está abierta y varios chats comparten cuenta.
const catalogos = new Map<string, Promise<Modelo[]>>();
function catalogo(cuenta: string) {
  let c = catalogos.get(cuenta);
  if (!c) {
    c = api.modelos(cuenta).catch((e) => { catalogos.delete(cuenta); throw e; });
    catalogos.set(cuenta, c);
  }
  return c;
}

interface Props {
  sid: string;
  info: Info;
  trabajando: boolean;
  avisar: (m: string) => void;
}

/**
 * Chips de modelo y esfuerzo del pie (como en Orca): muestran lo elegido y dejan cambiarlo. Son selects nativos con forma de
 * chip: se manejan con teclado y la lista abierta muestra el nombre completo.
 * El modelo cambia en caliente; el esfuerzo reinicia a claude con la misma conversación (ver apiConvoSettings). Con un turno
 * abierto quedan bloqueados: el servidor tampoco lo permite.
 */
export function Chips({ sid, info, trabajando, avisar }: Props) {
  const [modelos, setModelos] = useState<Modelo[]>([]);
  const [pendiente, setPendiente] = useState<{ model?: string; effort?: string }>({});
  const [ocupado, setOcupado] = useState(false);

  useEffect(() => {
    if (!info.cuentaId) return;
    let vivo = true;
    catalogo(info.cuentaId).then((m) => vivo && setModelos(m)).catch(() => {});
    return () => { vivo = false; };
  }, [info.cuentaId]);

  // Lo elegido se ve al instante; cuando el manager avisa el cambio (info nueva) manda lo que diga el servidor.
  useEffect(() => setPendiente({}), [info.modelo, info.esfuerzo]);

  const modelo = pendiente.model ?? info.modelo ?? '';
  const esfuerzo = pendiente.effort ?? info.esfuerzo ?? '';
  const elegido = modelos.find((m) => m.value === modelo);
  const esfuerzos = elegido?.efforts?.length ? elegido.efforts : ESFUERZOS;
  const bloqueado = trabajando || ocupado;
  const espera = trabajando ? ' · se puede cambiar cuando Claude termine el turno' : '';

  const cambiar = async (cambio: { model?: string; effort?: string }) => {
    setPendiente((p) => ({ ...p, ...cambio }));
    setOcupado(true);
    try {
      await api.ajustes(sid, cambio);
      avisar(cambio.effort !== undefined ? 'El esfuerzo nuevo se aplica desde el próximo mensaje: Claude arranca de nuevo con la misma conversación.' : '');
    } catch (e) {
      setPendiente({});
      avisar('No se pudo cambiar: ' + (e as Error).message);
    }
    setOcupado(false);
  };

  return <>
    <span className="cc-chip cc-chip-sel" title={'Modelo de la sesión' + espera}>
      <select aria-label="Modelo" value={modelo} disabled={bloqueado} onChange={(e) => cambiar({ model: e.target.value })}>
        <option value="">{!modelo && info.modeloActual ? info.modeloActual : 'Modelo de la cuenta'}</option>
        {modelos.filter((m) => m.value).map((m) => <option key={m.value} value={m.value}>{m.label}</option>)}
        {modelo && !elegido && <option value={modelo}>{modelo}</option>}
      </select>
    </span>
    <span className="cc-chip cc-chip-sel" title={'Esfuerzo de la sesión' + espera}>
      <select aria-label="Esfuerzo" value={esfuerzo} disabled={bloqueado} onChange={(e) => cambiar({ effort: e.target.value })}>
        <option value="">Esfuerzo por defecto</option>
        {esfuerzos.map((x) => <option key={x} value={x}>{ESFUERZO[x] ?? x}</option>)}
        {esfuerzo && !esfuerzos.includes(esfuerzo) && <option value={esfuerzo}>{ESFUERZO[esfuerzo] ?? esfuerzo}</option>}
      </select>
    </span>
  </>;
}
