declare function g(): [number, number, boolean];
declare function h(): Promise<[number, number]>;
export async function v1(items: number[]) {
  let a = 0, b = 0;
  for (const i of items) {
    [a, b] = [b, a + i];
  }
  let c = 0, d = 0;
  [c, d] = await h();
  let e = 1;
  if (items.length) {
    [e] = items;
  }
  let p = 0, q = 0;
  const cb = () => {
    [p, q] = [1, 2];
  };
  cb();
  let m = 0, n = 0;
  try {
    [m, n] = g() as unknown as [number, number];
  } catch {
    m = 1;
  }
  let r = 0, s = 0, t = false;
  switch (items.length) {
    case 1:
      [r, s, t] = g();
      break;
    default:
  }
  let u = 0, w = 0;
  [u = 5, ...[w]] = items;
  return a + b + c + d + e + p + q + m + n + r + s + (t ? 1 : 0) + u + w;
}
