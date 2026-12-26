function f() {
  return 1;
  log();
}
function log() {}
function initialized() {
  return 1;
  var x = 2;
}
function blockScoped() {
  return 1;
  let y;
}
function constant() {
  return 1;
  const z = 1;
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
