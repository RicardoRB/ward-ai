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
function multiline(name) {
  return render(name);
  function render(who) {
    return `hello
${who}`;
  }
}
function several() {
  return a() + b;
  // why
  function a() {
    return 'one \
two';
  }
  var b;
  async function c() {
    return `c
`;
  }
  function* d() {
    yield `d
`;
  }
  async function* e() {
    /* two
       lines */
  }
}
function thrown() {
  throw new Error('no');
  /** Joins. */
  function join() {
    return `
`;
  }
}
function typesOnly() {
  return 1;
  interface Row {
    name: string;
  }
  type Key = keyof Row;
  type Box<T> = {
    value: T;
  };
  declare const later: string;
  function read(row: Row): string;
  function read(row) {
    return `
`;
  }
}
