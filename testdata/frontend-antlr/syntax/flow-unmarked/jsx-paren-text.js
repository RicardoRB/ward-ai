export function Spinner(props: {a: number}) {
  return <p>(loading)</p>;
}
export function Wrap() {
  return <Box fallback={<p>(loading)</p>} />;
}
const identity = <T>(x: T): T => x;
const it = {
  [Symbol.asyncIterator](): $AsyncIterator<number, number, void> {
    return this;
  },
};
