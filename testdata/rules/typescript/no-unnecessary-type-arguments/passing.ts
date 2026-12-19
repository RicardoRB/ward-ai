interface Box<T = string, U = number> {
  value: T;
  extra: U;
}
type Pair<A, B = A> = [A, B];
type Stack<T = number> = T[];
const a: Box<number> = { value: 1, extra: 1 };
const b: Box<string, string> = { value: "a", extra: "b" };
const c: Pair<string, string> = ["a", "b"];
const d: Stack = [];
const e: Map<string, number> = new Map();
