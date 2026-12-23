import { describe, expect, it } from 'vitest';
import { pareceRuta } from './Markdown';

describe('rutas clickeables en el chat', () => {
  it('reconoce rutas de archivos', () => {
    for (const t of ['/home/yo/code/tienda/docs/2026-12-07-plan-cupones.md', '~/notas.md', './web/chat/src/Mapa.tsx',
      '../x/y.go', 'docs/ESTADO.md', 'internal/app/tray.go:42', '/tmp/cm-notas-v0.2.0.md']) expect(pareceRuta(t), t).toBe(true);
  });
  it('no toma código común como ruta', () => {
    for (const t of ['git status', 'npm ci', 'S.view', 'feat/acceso-rapido', 'a/b', 'v0.2.1', 'cm:abrir-ruta', 'http://127.0.0.1:8790/', '--force'])
      expect(pareceRuta(t), t).toBe(false);
  });
});
