function f() {
  return 1;
  log();
}
function log() {}
function assertNever(value: never): never {
  throw new Error(String(value));
}
function after(k: never): number {
  assertNever(k);
  return 1;
}
function noteOnly(): void {}
function stillReachable(): number {
  noteOnly();
  return 1;
}
