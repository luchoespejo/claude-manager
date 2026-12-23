// Llamadas al servidor del manager. Mismo origen: la cookie de la sesión viaja sola y el navegador pone el Origin que el
// servidor exige en las escrituras.
import type { EventoServidor } from './reductor';

async function pedir<T>(metodo: string, ruta: string, cuerpo?: unknown): Promise<T> {
  const r = await fetch(ruta, {
    method: metodo,
    headers: cuerpo === undefined ? undefined : { 'Content-Type': 'application/json' },
    body: cuerpo === undefined ? undefined : JSON.stringify(cuerpo),
  });
  if (!r.ok) throw new Error((await r.text()).trim() || r.statusText);
  return (r.status === 204 ? undefined : await r.json()) as T;
}

// Pedido de permiso abierto en el manager (internal/perms): lo manda el hook PermissionRequest de claude.
export interface Pedido {
  id: string;
  sid: string;
  tool: string;
  input: Record<string, any>;
  project?: unknown[]; // reglas que claude propone guardar en el proyecto
}

// Un modelo del catálogo de la cuenta (el mismo de /model en claude; internal/models).
export interface Modelo {
  value: string; // lo que va en --model ("" = el de la cuenta)
  label: string;
  description?: string;
  efforts?: string[];
}

// Desglose del contexto (lo que muestra /context): kind es used, free, buffer (reserva para compactar) o deferred (herramientas
// que se cargan cuando hacen falta y no cuentan en el total).
export interface UsoContexto {
  categories: { name: string; tokens: number; kind: string }[];
  totalTokens: number;
  maxTokens: number;
  percentage: number;
  model: string;
}

export const api = {
  conversacion: (sid: string) => pedir<{ eventos: EventoServidor[]; viva: boolean }>('GET', `/api/sessions/${sid}/convo`),
  enviar: (sid: string, text: string, images: string[] = []) => pedir<void>('POST', `/api/sessions/${sid}/convo/send`, { text, images }),
  // Miniatura de una imagen pegada (las del historial no tienen archivo: el nombre llega vacío).
  urlImagen: (sid: string, nombre: string) => `/api/sessions/${sid}/pegado/${encodeURIComponent(nombre)}`,
  interrumpir: (sid: string) => pedir<void>('POST', `/api/sessions/${sid}/convo/interrupt`),
  modelos: (cuenta: string) =>
    pedir<{ models?: Modelo[] }>('GET', `/api/profiles/${encodeURIComponent(cuenta)}/models`).then((r) => r.models ?? []),
  ajustes: (sid: string, cambio: { model?: string; effort?: string; permMode?: string }) => pedir<unknown>('POST', `/api/sessions/${sid}/convo/settings`, cambio),
  comandos: (sid: string) => pedir<Comando[]>('GET', `/api/sessions/${sid}/convo/commands`),
  contexto: (sid: string) => pedir<UsoContexto>('GET', `/api/sessions/${sid}/convo/context`),
  permisos: () => pedir<Pedido[]>('GET', '/api/permissions'),
  decidir: (id: string, decision: 'allow' | 'deny', extra: { always?: boolean; answers?: Record<string, string> } = {}) =>
    pedir<void>('POST', `/api/permissions/${id}`, { decision, ...extra }),
  // Una imagen pegada se guarda en el servidor (como en la terminal) y se nombra por su ruta: claude la lee con Read.
  imagen: async (sid: string, img: Blob): Promise<string> => {
    const r = await fetch(`/api/sessions/${sid}/image`, { method: 'POST', headers: { 'Content-Type': img.type }, body: img });
    if (!r.ok) throw new Error((await r.text()).trim() || r.statusText);
    return (await r.json()).path as string;
  },
  transcribir: async (audio: Blob): Promise<string> => {
    const r = await fetch('/api/transcribe', { method: 'POST', headers: { 'Content-Type': audio.type || 'audio/webm' }, body: audio });
    if (!r.ok) throw new Error((await r.text()).trim() || r.statusText);
    return String((await r.json()).text ?? '').trim();
  },
  precalentar: () => fetch('/api/transcribe/warm', { method: 'POST' }).catch(() => undefined),
};

// Comando de barra (skill, comando propio o de un plugin) para el buscador de «/».
export interface Comando { name: string; description: string; origin?: string; args?: string }
