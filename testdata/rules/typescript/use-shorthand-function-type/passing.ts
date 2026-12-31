type Handler = (event: string) => void;
// interface Handler {
const quoted1032 = "interface Handler {";
const templated1032 = `interface Handler {`; // ward #1032
declare module 'some-lib' {
  interface Renderer {
    (content: string): string;
  }
}
declare global {
  interface Callback {
    (code: number): void;
  }
}
interface Bound extends Root {
  (): void;
}
