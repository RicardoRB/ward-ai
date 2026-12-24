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
function dead17() {
  return 1;
  function first() {
    return `a
b`;
  }
  run();
}
function dead25() {
  return 1;
  const f = () => `
`;
}
function dead30() {
  return 1;
  function first() {
    return `a
b`;
  }
  class Later {}
}
function dead38() {
  return 1;
  function first() {
    return `a
b`;
  }
  var x = 1;
}
function dead46() {
  return 1;
  var s = `
`;
}
function dead51() {
  return 1;
  function first() {
    return `a
b`;
  }
  type(1);
}
function dead59() {
  return 1;
  function first() {
    return `a
b`;
  }
  declare(1);
}
function dead67() {
  return 1;
  function first() {
    return `a
b`;
  }
  enum Kind { A }
}
