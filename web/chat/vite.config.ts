import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';

// La isla del chat se compila a un módulo ES que el servidor Go embebe en el binario (internal/web/static/chat). El JS plano
// del manager lo carga recién al abrir un chat (import dinámico): quien usa solo la terminal no lo baja nunca.
// El resultado se versiona: el manager se actualiza con git pull + go build, sin node.
export default defineConfig({
  plugins: [react()],
  define: { 'process.env.NODE_ENV': '"production"' },
  build: {
    outDir: '../../internal/web/static/chat',
    emptyOutDir: true,
    // Build normal (no de biblioteca, que deja los espacios para que otro bundler pueda podar): un solo archivo minificado que
    // conserva los exports mount y unmount.
    cssCodeSplit: false,
    rollupOptions: {
      input: 'src/main.tsx',
      preserveEntrySignatures: 'exports-only',
      output: { entryFileNames: 'chat.js', assetFileNames: 'chat[extname]', inlineDynamicImports: true },
    },
  },
});
