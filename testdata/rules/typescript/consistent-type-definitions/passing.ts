
interface Point {
  x: number;
  y: number;
}
type Id = string | number;
type Both = { a: number } & { b: number };
type Mapped = { [K in Keys]: number };
// type A = { x: number };
const text = 'type A = { x: number };';
