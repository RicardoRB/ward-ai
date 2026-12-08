function f(x) {
  if (x) {
    return 1;
  }
  return 2;
}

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
export function hoistedNames(): number {
  return 1;
  var t: number, r: Map<string, () => void>;
}
export function hoistedFunction(): number {
  return 1;
  function inner(): void {}
}
