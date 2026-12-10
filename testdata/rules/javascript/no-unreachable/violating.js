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
