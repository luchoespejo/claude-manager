// Punto de entrada de la isla del chat. El manager es JS plano: para él esto es un módulo con dos funciones, mount y unmount.
// React vive solo dentro del contenedor que se le da; el resto de la página no cambia.
import { createRoot, type Root } from 'react-dom/client';
import { Conversacion, type Info } from './Conversacion';
import './estilos.css';

const raices = new WeakMap<Element, Root>();

/** Monta (o actualiza, si ya estaba) la conversación de la sesión sid en el elemento el. */
export function mount(el: Element, sid: string, info: Info) {
  let r = raices.get(el);
  if (!r) {
    r = createRoot(el);
    raices.set(el, r);
  }
  r.render(<Conversacion sid={sid} info={info} />);
}

/** Desmonta la conversación: cierra su WebSocket y libera la memoria. */
export function unmount(el: Element) {
  raices.get(el)?.unmount();
  raices.delete(el);
}
