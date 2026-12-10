// @flow @enableX
function f(
  a: A,
  b: B,
): Promise<X> | Thenable<Y> {}
function g(x: Array<{a: [number, string]}>) {}
const h = async (
  a: A,
): Promise<X> | Thenable<Y> => a;
