function h() {
  return arguments[0];
}
function g() {
  return fn(arguments);
}
function outer() {
  function inner(arguments) {
    return arguments;
  }
  return inner(arguments);
}
