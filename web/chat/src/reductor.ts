// Reductor de la conversación: convierte los eventos del servidor (cada uno con `seq`) en mensajes y permisos pendientes.
// Es puro e inmutable a nivel de mensaje: un mensaje que cambia es un objeto nuevo, así React saltea los que no cambiaron.
// Portado del IDE. Los permisos del manager no vienen por acá (van por el hook PermissionRequest y /api/permissions): el caso
// control_request queda para cuando claude los pida por el stream, y reglasDeProyecto se usa para mostrarlos.

export interface Bloque {
  tipo: 'text' | 'tool_use' | 'thinking' | 'tool_result';
  texto: string; // texto, o salida de la herramienta
  nombre: string; // nombre de la herramienta
  json: string; // entrada de la herramienta, a medida que llega
  id: string; // tool_use_id
  esError: boolean;
}

export interface Mensaje {
  id: number;
  rol: 'usuario' | 'asistente' | 'herramienta';
  bloques: Bloque[];
  imagenes?: string[]; // nombres de las imágenes que iban en el mensaje del usuario
  archivos?: string[]; // nombres de los demás adjuntos (a claude le llegaron como @ruta)
}

export interface Permiso {
  id: string;
  herramienta: string;
  input: Record<string, unknown>;
  descripcion: string;
  // Reglas que claude propone guardar en la configuración local del proyecto (destino localSettings), ya como texto
  // («Bash(mkdir x)»). Vacío si no propuso ninguna: entonces no se ofrece «Siempre en este proyecto».
  reglasProyecto: string[];
}

export interface Resultado {
  esError: boolean;
  subtipo: string;
  turnos: number;
  costoUSD: number;
}

export interface Estado {
  mensajes: Mensaje[];
  permisos: Permiso[];
  resultado: Resultado | null;
  ultimoSeq: number;
  // Cuánto trabajó el agente en cada turno (duration_ms del result), por id del mensaje del usuario que lo abrió.
  duraciones: Record<number, number>;
  // Uso del contexto para el aro de la caja: lo que ocupa la conversación (usage de la última respuesta) y la ventana del
  // modelo (contextWindow del result). 0 = todavía no se sabe.
  contexto: { usados: number; ventana: number };
}

/** Lo que manda el servidor: el JSON de claude más el número de secuencia. */
export interface EventoServidor {
  seq: number;
  tipo: string;
  dato: Record<string, any>; // JSON de claude: su forma la define claude, se lee de forma defensiva
}

export const estadoInicial = (): Estado => ({ mensajes: [], permisos: [], resultado: null, ultimoSeq: 0, duraciones: {}, contexto: { usados: 0, ventana: 0 } });

// Tokens que ocupa una respuesta en el contexto: lo que entró (incluido lo cacheado) más lo que salió.
const ocupados = (u: any): number => u ? Number(u.input_tokens ?? 0) + Number(u.cache_creation_input_tokens ?? 0) + Number(u.cache_read_input_tokens ?? 0) + Number(u.output_tokens ?? 0) : 0;

function contextoDe(c: Estado['contexto'], ev: EventoServidor): Estado['contexto'] {
  const d = ev.dato ?? {};
  if (ev.tipo === 'assistant') {
    const n = ocupados(d.message?.usage);
    return n ? { ...c, usados: n } : c;
  }
  if (ev.tipo === 'stream_event' && d.event?.type === 'message_start') {
    const n = ocupados(d.event.message?.usage);
    return n ? { ...c, usados: n } : c;
  }
  if (ev.tipo === 'result' && d.modelUsage && typeof d.modelUsage === 'object') {
    const v = Math.max(0, ...Object.values(d.modelUsage).map((m: any) => Number(m?.contextWindow ?? 0)));
    return v ? { ...c, ventana: v } : c;
  }
  return c;
}

const bloqueVacio = (): Bloque => ({ tipo: 'text', texto: '', nombre: '', json: '', id: '', esError: false });

function reemplazarUltimo(ms: Mensaje[], f: (m: Mensaje) => Mensaje): Mensaje[] {
  if (ms.length === 0) return ms;
  const copia = ms.slice();
  copia[copia.length - 1] = f(copia[copia.length - 1]);
  return copia;
}

function ultimoEsAsistente(s: Estado): boolean {
  return s.mensajes.length > 0 && s.mensajes[s.mensajes.length - 1].rol === 'asistente';
}

export function aplicar(s: Estado, ev: EventoServidor): Estado {
  const n = aplicarMensajes(s, ev);
  if (n === s) return s;
  const c = contextoDe(n.contexto, ev);
  return c === n.contexto ? n : { ...n, contexto: c };
}

function aplicarMensajes(s: Estado, ev: EventoServidor): Estado {
  if (ev.seq <= s.ultimoSeq) return s; // al reconectar puede llegar algo repetido
  const base: Estado = { ...s, ultimoSeq: ev.seq };
  const d = ev.dato;

  switch (ev.tipo) {
    case 'prompt':
      return {
        ...base,
        resultado: null,
        mensajes: [...s.mensajes, {
          id: ev.seq, rol: 'usuario', bloques: [{ ...bloqueVacio(), texto: String(d.texto ?? '') }],
          ...(Array.isArray(d.imagenes) && d.imagenes.length ? { imagenes: d.imagenes.map(String) } : {}),
          ...(Array.isArray(d.archivos) && d.archivos.length ? { archivos: d.archivos.map(String) } : {}),
        }],
      };

    case 'stream_event': {
      const e = d.event ?? {};
      if (e.type === 'message_start') {
        return { ...base, mensajes: [...s.mensajes, { id: ev.seq, rol: 'asistente', bloques: [] }] };
      }
      if (!ultimoEsAsistente(s)) return base;
      if (e.type === 'content_block_start') {
        const b = e.content_block ?? {};
        const nuevo: Bloque = { ...bloqueVacio(), tipo: b.type, nombre: b.name ?? '', id: b.id ?? '' };
        return { ...base, mensajes: reemplazarUltimo(s.mensajes, (m) => ({ ...m, bloques: [...m.bloques, nuevo] })) };
      }
      if (e.type === 'content_block_delta') {
        const delta = e.delta ?? {};
        return {
          ...base,
          mensajes: reemplazarUltimo(s.mensajes, (m) => {
            const bloques = m.bloques.slice();
            const b = { ...bloques[e.index] };
            if (!bloques[e.index]) return m;
            if (delta.type === 'text_delta') b.texto += delta.text ?? '';
            else if (delta.type === 'input_json_delta') b.json += delta.partial_json ?? '';
            bloques[e.index] = b;
            return { ...m, bloques };
          }),
        };
      }
      return base;
    }

    case 'asistente': {
      // Respuesta completa importada del transcript de la terminal (en el chat las respuestas llegan en partes, por stream_event).
      const contenido = d.message?.content;
      if (!Array.isArray(contenido)) return base;
      const bloques: Bloque[] = contenido
        .filter((c: any) => c?.type === 'text' || c?.type === 'tool_use')
        .map((c: any) => ({
          ...bloqueVacio(),
          tipo: c.type,
          texto: c.type === 'text' ? String(c.text ?? '') : '',
          nombre: String(c.name ?? ''),
          id: String(c.id ?? ''),
          json: c.type === 'tool_use' ? JSON.stringify(c.input ?? {}) : '',
        }));
      if (bloques.length === 0) return base;
      return { ...base, mensajes: [...s.mensajes, { id: ev.seq, rol: 'asistente', bloques }] };
    }

    case 'user': {
      // Resultados de herramientas: claude los devuelve como mensajes «user» con bloques tool_result.
      const contenido = d.message?.content;
      if (!Array.isArray(contenido)) return base;
      const bloques: Bloque[] = contenido
        .filter((c: any) => c?.type === 'tool_result')
        .map((c: any) => ({
          ...bloqueVacio(),
          tipo: 'tool_result' as const,
          id: String(c.tool_use_id ?? ''),
          esError: c.is_error === true,
          texto: typeof c.content === 'string' ? c.content : Array.isArray(c.content) ? c.content.map((x: any) => x?.text ?? '').join('\n') : '',
        }));
      if (bloques.length === 0) return base;
      return { ...base, mensajes: [...s.mensajes, { id: ev.seq, rol: 'herramienta', bloques }] };
    }

    case 'control_request': {
      const r = d.request ?? {};
      if (r.subtype !== 'can_use_tool') return base;
      const p: Permiso = {
        id: String(d.request_id),
        herramienta: String(r.tool_name ?? ''),
        input: (r.input ?? {}) as Record<string, unknown>,
        descripcion: String(r.description ?? ''),
        reglasProyecto: reglasDeProyecto(r.permission_suggestions),
      };
      return { ...base, permisos: [...s.permisos.filter((x) => x.id !== p.id), p] };
    }

    case 'reanudada':
      // El servidor retomó la tarea con otro proceso de claude: un permiso pendiente del anterior ya no se puede responder.
      // Si el turno anterior quedó abierto (el servidor se cayó a mitad), se lo cierra como «cortado» para que no figure trabajando.
      return {
        ...base,
        permisos: [],
        resultado: s.resultado ?? (s.mensajes.length > 0 ? { esError: true, subtipo: 'cortado', turnos: 0, costoUSD: 0 } : null),
      };

    case 'result': {
      const usuario = [...s.mensajes].reverse().find((m) => m.rol === 'usuario');
      const ms = Number(d.duration_ms ?? 0);
      return {
        ...base,
        permisos: [],
        duraciones: usuario && ms > 0 ? { ...s.duraciones, [usuario.id]: ms } : s.duraciones,
        resultado: { esError: d.is_error === true, subtipo: String(d.subtype ?? ''), turnos: Number(d.num_turns ?? 0), costoUSD: Number(d.total_cost_usd ?? 0) },
      };
    }

    default:
      return base;
  }
}

/** Quita un permiso de la lista (al responderlo desde esta interfaz, sin esperar al servidor). */
export function resolverPermiso(s: Estado, id: string): Estado {
  return { ...s, permisos: s.permisos.filter((p) => p.id !== id) };
}

// reglasDeProyecto lee las sugerencias de claude con destino localSettings y las escribe como en settings.json.
export function reglasDeProyecto(sugerencias: unknown): string[] {
  if (!Array.isArray(sugerencias)) return [];
  const out: string[] = [];
  for (const sg of sugerencias as { type?: string; destination?: string; rules?: { toolName?: string; ruleContent?: string }[] }[]) {
    if (sg?.destination !== 'localSettings' || sg.type !== 'addRules' || !Array.isArray(sg.rules)) continue;
    for (const r of sg.rules) if (r?.toolName) out.push(r.ruleContent ? `${r.toolName}(${r.ruleContent})` : r.toolName);
  }
  return out;
}

export interface Turno {
  id: number; // id del mensaje del usuario que lo abre (0 para lo que vino antes del primer mensaje)
  mensajes: Mensaje[];
}

// partirTurnos agrupa los mensajes por turno: cada mensaje del usuario abre uno nuevo.
export function partirTurnos(mensajes: Mensaje[]): Turno[] {
  const out: Turno[] = [];
  for (const m of mensajes) {
    if (m.rol === 'usuario' || out.length === 0) out.push({ id: m.rol === 'usuario' ? m.id : 0, mensajes: [] });
    out[out.length - 1].mensajes.push(m);
  }
  return out;
}

// Mensajes que llegan con rol de usuario pero no los escribió la persona: el resumen con que claude retoma después de
// compactar el contexto y los avisos de tareas en segundo plano. claude los guarda como texto del usuario, así que se reconocen
// por cómo empiezan. En el hilo se muestran como una marca chica, no como un mensaje tuyo.
export type Interno = 'compactado' | 'tarea';
const INTERNOS: [RegExp, Interno][] = [
  [/^\s*(<artifact-content-authored-by-others\/>|This session is being continued from a previous conversation)/, 'compactado'],
  [/^\s*<task-notification>/, 'tarea'],
];
export function mensajeInterno(m?: Mensaje): Interno | null {
  if (m?.rol !== 'usuario') return null;
  const t = m.bloques[0]?.texto ?? '';
  for (const [re, tipo] of INTERNOS) if (re.test(t)) return tipo;
  return null;
}
export const NOMBRE_INTERNO: Record<Interno, string> = { compactado: 'Contexto compactado', tarea: 'Aviso de tarea en segundo plano' };

const EDICION = new Set(['Edit', 'Write', 'MultiEdit', 'NotebookEdit']);
const LECTURA = new Set(['Read', 'Glob', 'Grep', 'LS']);

// resumenTurno cuenta lo que hizo el agente en un turno, para la línea plegada de la maqueta («editó 2 archivos · 3 comandos ·
// 5 lecturas»). Los archivos editados se cuentan una vez aunque se editen varias veces.
export function resumenTurno(mensajes: Mensaje[]): { archivos: number; comandos: number; lecturas: number } {
  const archivos = new Set<string>();
  let comandos = 0;
  let lecturas = 0;
  for (const m of mensajes) {
    for (const b of m.bloques) {
      if (b.tipo !== 'tool_use') continue;
      if (b.nombre === 'Bash') comandos++;
      else if (LECTURA.has(b.nombre)) lecturas++;
      else if (EDICION.has(b.nombre)) {
        let ruta = '';
        try { const i = JSON.parse(b.json || '{}'); ruta = String(i.file_path ?? i.notebook_path ?? ''); } catch { /* entrada incompleta */ }
        archivos.add(ruta || `#${b.id}`);
      }
    }
  }
  return { archivos: archivos.size, comandos, lecturas };
}
