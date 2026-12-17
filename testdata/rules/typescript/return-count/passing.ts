export function pair(flag: boolean) {
  if (flag) {
    return 1;
  }
  return 2;
}

export function nested(flag: boolean) {
  const first = () => {
    return 1;
  };
  const second = () => {
    return 2;
  };
  if (flag) {
    return first();
  }
  return second();
}

export const note = 'return 1; return 2; return 3;';
// return 1; return 2; return 3;
export const template = `return 1; return 2; return 3;`; // ward #1032
