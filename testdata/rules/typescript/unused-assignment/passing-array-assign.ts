export function f(g: () => [number, number, boolean], on: boolean) {
  let flag = false;
  let a = 0, b = 0;
  if (on) {
    [a, b, flag] = g();
  }
  return flag ? a + b : 0;
}
