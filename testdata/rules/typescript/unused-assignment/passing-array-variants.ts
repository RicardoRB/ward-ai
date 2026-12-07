export function v1(items: number[], g: () => [number, number]) {
  let a = 0, b = 0;
  for (const i of items) {
    [a, b] = [b, a + i];
  }
  let e = 1;
  if (items.length) {
    [e] = items;
  }
  let p = 0, q = 0;
  const cb = () => {
    [p, q] = g();
  };
  cb();
  let u = 0, w = 0;
  if (items.length) {
    [u = 5, ...[w]] = items;
  }
  return a + b + e + p + q + u + w;
}
