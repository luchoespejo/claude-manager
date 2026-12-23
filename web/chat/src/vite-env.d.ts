// Lo puede ofrecer algo que envuelva a la página; en un navegador común no está.
interface Window { cmEscritorio?: { rutaDe: (archivo: File) => string } }

declare module '*?raw' {
  const texto: string;
  export default texto;
}
