export function f(g: () => [number, number, boolean]) {
  let flag = false;
  let a = 0, b = 0;
  [a, b, flag] = g();
  return flag ? a + b : 0;
}
