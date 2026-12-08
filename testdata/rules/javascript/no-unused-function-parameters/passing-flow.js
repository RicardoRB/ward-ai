// @flow
export function bind(this: Foo, x: number): number {
  return x;
}
export const f = function (this: Element): number {
  return 1;
};
