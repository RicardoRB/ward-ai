
type Handler = (event: string) => void;
interface Both {
  (event: string): void;
  name: string;
}
interface Derived extends Base {
  (event: string): void;
}
// interface A { (x: number): void }
const text = 'interface A { (x: number): void }';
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
