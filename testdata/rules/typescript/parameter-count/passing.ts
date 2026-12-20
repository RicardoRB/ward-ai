export function f(a: number, b: number, c: number): void {}
export const compose = (
  first: number,
  second: number,
  third: number
): ((left: number, right: number) => number) => {
  return (left, right) => left + right + first + second + third;
};
export function bound(this: Window, a: number, b: number, c: number): void {}
