// @flow
export function Spinner() {
  return <p>(loading)</p>;
}
export function Wrap() {
  return <Box fallback={<p>(loading)</p>} />;
}
export function Child() {
  return <Box><p>(loading)</p></Box>;
}
const identity = <T>(x: T): T => x;
const pair = <A, B>(a: A, b: B): [A, B] => [a, b];
const el = <b>(a: number)</b>;
