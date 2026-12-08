function f(x) {
  if (x) {
    return 1;
  }
  return 2;
}
function hoistedNames() {
  return 1;
  var t, r;
}
function hoistedFunction() {
  return 1;
  function inner() {}
}
function afterThrow() {
  throw new Error("no");
  function helper() {}
}
