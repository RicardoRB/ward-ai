export function f(g, on) {
  let flag = false;
  let a = 0, b = 0;
  if (on) {
    [a, b, flag] = g();
  }
  return flag ? a + b : 0;
}
