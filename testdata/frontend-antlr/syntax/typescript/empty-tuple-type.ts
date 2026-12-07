export class E<T = []> {}
export const a: [] = [];
export const b: Array<[]> = [];
export type D<T = [], U = []> = [T, U];
export type F = Map<string, []>;
export function g<T extends [] = []>(): T {
  return [] as T;
}
