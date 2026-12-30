let first = undefined;
var second = undefined;
function empty() {
  return undefined;
}
function stop(): void {
  return undefined;
}
function wait(): Promise<void> {
  return undefined;
}
function maybe(): void | undefined {
  return undefined;
}
function halt(): never | void {
  return undefined;
}
function check(value: unknown): asserts value is string {
  return undefined;
}
type Nothing = void;
export function gone(): Nothing {
  return undefined;
}
export function anything(): any {
  return undefined;
}
export function factory(): () => number | undefined {
  return function () { return undefined; };
}
