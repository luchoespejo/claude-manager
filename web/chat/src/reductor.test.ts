import { describe, expect, it } from 'vitest';
import crudo from './fixtures/eventos.ndjson?raw';
import { aplicar, estadoInicial, mensajeInterno, partirTurnos, reglasDeProyecto, resolverPermiso, resumenTurno, type EventoServidor, type Mensaje } from './reductor';

// Los eventos reales de una sesión de claude (capturados en F0), numerados como los manda el servidor.
const reales: EventoServidor[] = crudo
  .trim()
  .split('\n')
  .map((l, i) => {
    const dato = JSON.parse(l);
    return { seq: i + 1, tipo: dato.type, dato };
  });

describe('reductor de la conversación', () => {
  it('reconstruye el texto de la respuesta a partir de los deltas reales', () => {
    const s = reales.reduce(aplicar, estadoInicial());
    const asistente = s.mensajes.filter((m) => m.rol === 'asistente');
    expect(asistente.length).toBeGreaterThan(0);
    const texto = asistente.flatMap((m) => m.bloques).filter((b) => b.tipo === 'text').map((b) => b.texto).join('');
    expect(texto.length).toBeGreaterThan(100);
    expect(s.resultado).not.toBeNull();
    expect(s.ultimoSeq).toBe(reales.length);
  });

  it('un evento repetido (reconexión) no se aplica dos veces', () => {
    const una = reales.reduce(aplicar, estadoInicial());
    const dos = [...reales, ...reales].reduce(aplicar, estadoInicial());
    expect(dos.mensajes).toEqual(una.mensajes);
  });

  it('el prompt del usuario aparece como mensaje y limpia el resultado anterior', () => {
    let s = reales.reduce(aplicar, estadoInicial());
    s = aplicar(s, { seq: s.ultimoSeq + 1, tipo: 'prompt', dato: { texto: 'otra cosa' } });
    expect(s.resultado).toBeNull();
    const ultimo = s.mensajes[s.mensajes.length - 1];
    expect(ultimo.rol).toBe('usuario');
    expect(ultimo.bloques[0].texto).toBe('otra cosa');
  });

  it('un pedido de permiso se guarda y se quita al resolverlo o al terminar el turno', () => {
    const pedido: EventoServidor = {
      seq: 1,
      tipo: 'control_request',
      dato: { type: 'control_request', request_id: 'p1', request: { subtype: 'can_use_tool', tool_name: 'Bash', input: { command: 'ls' } } },
    };
    let s = aplicar(estadoInicial(), pedido);
    expect(s.permisos).toHaveLength(1);
    expect(s.permisos[0].input.command).toBe('ls');
    expect(resolverPermiso(s, 'p1').permisos).toHaveLength(0);
    s = aplicar(s, { seq: 2, tipo: 'result', dato: { type: 'result', is_error: false } });
    expect(s.permisos).toHaveLength(0);
  });

  it('las reglas «siempre en este proyecto» son solo las sugerencias addRules con destino localSettings', () => {
    // Forma real de permission_suggestions (capturada de claude 2.1.337 con un mkdir).
    const sug = [
      { type: 'addRules', rules: [{ toolName: 'Bash', ruleContent: 'mkdir -p carpeta-x/sub' }], behavior: 'allow', destination: 'localSettings' },
      { type: 'addDirectories', directories: ['/tmp/x'], destination: 'session' },
      { type: 'setMode', mode: 'acceptEdits', destination: 'session' },
    ];
    expect(reglasDeProyecto(sug)).toEqual(['Bash(mkdir -p carpeta-x/sub)']);
    expect(reglasDeProyecto([{ type: 'setMode', mode: 'acceptEdits', destination: 'session' }])).toEqual([]);
    expect(reglasDeProyecto(undefined)).toEqual([]);
  });

  it('parte los turnos por mensaje del usuario, guarda cuánto duró cada uno y cuenta lo que hizo', () => {
    let s = aplicar(estadoInicial(), { seq: 1, tipo: 'prompt', dato: { texto: 'uno' } });
    s = aplicar(s, { seq: 2, tipo: 'result', dato: { type: 'result', duration_ms: 240000 } });
    s = aplicar(s, { seq: 3, tipo: 'prompt', dato: { texto: 'dos' } });
    expect(s.duraciones).toEqual({ 1: 240000 });
    const herr = (nombre: string, json: string) => ({ tipo: 'tool_use' as const, texto: '', nombre, json, id: nombre + json, esError: false });
    const msjs: Mensaje[] = [
      ...s.mensajes.slice(0, 1),
      { id: 9, rol: 'asistente', bloques: [herr('Edit', '{"file_path":"a.go"}'), herr('Edit', '{"file_path":"a.go"}'), herr('Write', '{"file_path":"b.go"}'), herr('Bash', '{}'), herr('Read', '{}'), herr('Grep', '{}')] },
      ...s.mensajes.slice(1),
    ];
    const turnos = partirTurnos(msjs);
    expect(turnos.map((t) => t.id)).toEqual([1, 3]);
    expect(resumenTurno(turnos[0].mensajes)).toEqual({ archivos: 2, comandos: 1, lecturas: 2 });
  });

  it('ignora lo que no conoce sin romperse', () => {
    const s = aplicar(estadoInicial(), { seq: 1, tipo: 'algo_nuevo', dato: {} });
    expect(s.mensajes).toHaveLength(0);
    expect(s.ultimoSeq).toBe(1);
  });
});

describe('reanudada', () => {
  it('descarta los permisos pendientes del proceso anterior', () => {
    let s = estadoInicial();
    s = aplicar(s, { seq: 1, tipo: 'control_request', dato: { request_id: 'r1', request: { subtype: 'can_use_tool', tool_name: 'Bash', input: {} } } });
    expect(s.permisos).toHaveLength(1);
    s = aplicar(s, { seq: 2, tipo: 'reanudada', dato: { type: 'reanudada' } });
    expect(s.permisos).toHaveLength(0);
    expect(s.ultimoSeq).toBe(2);
  });
});

describe('uso del contexto', () => {
  it('toma lo ocupado de la última respuesta y la ventana del result', () => {
    let s = estadoInicial();
    s = aplicar(s, { seq: 1, tipo: 'assistant', dato: { message: { usage: { input_tokens: 2, cache_creation_input_tokens: 100, cache_read_input_tokens: 900, output_tokens: 8 } } } });
    s = aplicar(s, { seq: 2, tipo: 'result', dato: { subtype: 'success', modelUsage: { 'claude-x': { contextWindow: 200000 } } } });
    expect(s.contexto).toEqual({ usados: 1010, ventana: 200000 });
    s = aplicar(s, { seq: 3, tipo: 'stream_event', dato: { event: { type: 'message_start', message: { usage: { input_tokens: 5, cache_read_input_tokens: 2000 } } } } });
    expect(s.contexto.usados).toBe(2005);
  });
});

describe('mensajes internos', () => {
  const usuario = (texto: string): Mensaje => ({ id: 1, rol: 'usuario', bloques: [{ tipo: 'text', texto, nombre: '', json: '', id: '', esError: false }] });
  it('reconoce el resumen de compactación y los avisos de tareas', () => {
    expect(mensajeInterno(usuario('<artifact-content-authored-by-others/>\nThe summarized conversation…'))).toBe('compactado');
    expect(mensajeInterno(usuario('This session is being continued from a previous conversation that ran out of context.'))).toBe('compactado');
    expect(mensajeInterno(usuario('<task-notification>\n<task-id>b1</task-id>'))).toBe('tarea');
  });
  it('no confunde un mensaje tuyo que los menciona', () => {
    expect(mensajeInterno(usuario('qué es un <task-notification>?'))).toBeNull();
    expect(mensajeInterno(usuario('dale, seguí'))).toBeNull();
  });
});
