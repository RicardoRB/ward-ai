interface Box<T = string, U = number> {
  value: T;
  extra: U;
}
type Stack<T = number> = T[];
const a: Box<string> = { value: "a", extra: 1 };
const b: Box<boolean, number> = { value: true, extra: 1 };
const c: Stack<number> = [];
