export function pair(a: number): number {
  for (let i = 0; i < a; i++) {
    a += i;
  }
  const b = a + 1;
  return b;
}
// A comment; it may hold a semicolon.
type Pair = {left: string; right: number};
export const text: Pair = {left: 'a; b', right: 1};

const CASE_U = 1, CASE_R = 2, CASE_D = 3;
export const caseIdentifiers = (h: number, a: number, b: number): number[] => {
  switch (h) {
    case CASE_U:
      return [a, b];
    case CASE_R:
      return [b, a];
    case CASE_D:
      return [b, b];
  }
  return [a, a];
};
export function guard(list: number[], target: {[key: string]: number}): void {
  const key = 'a'
  ;(target as {[key: string]: number})[key] = list.length
  ;[list.length, 2].forEach(() => undefined)
  if (list.length) {
    list.pop()
  }
  ;(list as number[]).push(1)
}
export const doubled = (list: number[]): number => list.length;;
export const total = (a: number, b: number): number => a + b;;
