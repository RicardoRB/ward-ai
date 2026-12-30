function identity<T>(value: T): T {
  return value;
}
function pair<A, B extends A>(first: A, second: B): [A, B] {
  return [first, second];
}
function keys<T>(value: T): keyof T {
  return undefined as keyof T;
}
function pick<T, K extends keyof T>(value: T, key: K): T[K] {
  return value[key];
}
const same = <T,>(value: T): T => value;
function plain(value: string): string {
  return value;
}
const infer = <TData>(data: TData) => ({ data });
function withDefault<U>(mapper = (value: string) => value as U) {
  return mapper;
}
function record<T>(seen: Map<string, T>): void {
  log(seen);
}
function nested<T>(rows: Array<Set<T>>): number {
  return rows.length;
}
