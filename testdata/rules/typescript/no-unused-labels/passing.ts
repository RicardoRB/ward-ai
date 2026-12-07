outer: for (const x of xs) {
  for (const y of ys) {
    break outer;
  }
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
