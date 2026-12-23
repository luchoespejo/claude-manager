import { createContext, memo, useContext, useRef, useState, type MouseEvent, type ReactNode } from 'react';
import ReactMarkdown from 'react-markdown';
import remarkGfm from 'remark-gfm';

// El texto lo escribe un agente: se trata como no confiable. react-markdown NO interpreta HTML crudo (no hay rehype-raw),
// así que un <script> o un <img onerror> del modelo se ve como texto. Los links se abren afuera y sin dar acceso a la ventana.
// memo: durante el stream solo se vuelve a renderizar el bloque que cambió.
export const Markdown = memo(function Markdown({ texto, sid }: { texto: string; sid: string }) {
  return (
    <div className="markdown">
      <ReactMarkdown
        remarkPlugins={[remarkGfm]}
        components={{
          pre: ({ children }) => <BloqueCodigo>{children}</BloqueCodigo>,
          code: ({ children, className }) => <CodigoEnLinea sid={sid} className={className}>{children}</CodigoEnLinea>,
          a: ({ href, children }) => (
            <a href={href} target="_blank" rel="noopener noreferrer">
              {children}
            </a>
          ),
        }}
      >
        {texto}
      </ReactMarkdown>
    </div>
  );
});

// Una ruta en `código` dentro del texto («Está en `/home/…/plan.md`») se puede abrir como en la terminal: el clic manda el
// evento «cm:abrir-ruta» y el JS plano muestra el mismo menú (abrir en la app, en el panel derecho, en VS Code, copiar). El
// servidor resuelve la ruta contra la carpeta de la sesión y dice si existe. Dentro de un bloque de código no se toca nada.
const EnBloque = createContext(false);
// Absoluta, con ~, relativa con ./ o ../, o con al menos una carpeta y extensión (docs/plan.md); opcional :línea al final.
const RUTA = /^(?:~?\/|\.{1,2}\/)?(?:[\w.@+-]+\/)*[\w.@+-]+(?::\d+)?$/;
export const pareceRuta = (t: string) => RUTA.test(t) && (/^(~?\/|\.{1,2}\/)/.test(t) || (t.includes('/') && /\.\w{1,8}(:\d+)?$/.test(t)));

function CodigoEnLinea({ sid, className, children }: { sid: string; className?: string; children?: ReactNode }) {
  const enBloque = useContext(EnBloque);
  const texto = typeof children === 'string' ? children.trim() : '';
  if (enBloque || !sid || !pareceRuta(texto)) return <code className={className}>{children}</code>;
  const abrir = (e: MouseEvent) => {
    const m = /^(.*?)(?::(\d+))?$/.exec(texto)!;
    dispatchEvent(new CustomEvent('cm:abrir-ruta', { detail: { sid, path: m[1], line: m[2] ? Number(m[2]) : 0, x: e.clientX, y: e.clientY } }));
  };
  return (
    <code className="cc-ruta" role="button" tabIndex={0} title="Abrir este archivo" onClick={abrir}
      onKeyDown={(e) => { if (e.key === 'Enter') { const r = e.currentTarget.getBoundingClientRect(); abrir({ clientX: r.left, clientY: r.bottom } as MouseEvent); } }}>
      {children}
    </code>
  );
}

// Bloque de código con botón de copiar (como en claude.ai y Orca): copia el texto tal cual se ve, sin tener que seleccionarlo
// (en un bloque largo con scroll horizontal, seleccionar a mano se corta). Al copiar muestra ✓ un momento.
function BloqueCodigo({ children }: { children: ReactNode }) {
  const pre = useRef<HTMLPreElement>(null);
  const [copiado, setCopiado] = useState(false);
  const copiar = async () => {
    try {
      await navigator.clipboard.writeText(pre.current?.innerText.replace(/\n$/, '') ?? '');
      setCopiado(true);
      setTimeout(() => setCopiado(false), 1500);
    } catch { /* sin permiso de portapapeles: no hay nada útil que mostrar */ }
  };
  return (
    <div className="cc-bloque">
      <EnBloque.Provider value={true}><pre ref={pre}>{children}</pre></EnBloque.Provider>
      <button type="button" className={'cc-copiar' + (copiado ? ' cc-copiado' : '')} onClick={copiar}
        aria-label={copiado ? 'Copiado' : 'Copiar'} title={copiado ? 'Copiado' : 'Copiar'}>
        {copiado
          ? <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M5 12l5 5 9-10" /></svg>
          : <svg viewBox="0 0 24 24" aria-hidden="true"><rect x="9" y="9" width="11" height="11" rx="2" /><path d="M5 15V6a2 2 0 0 1 2-2h9" /></svg>}
      </button>
    </div>
  );
}
