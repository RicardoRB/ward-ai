let total = 0;
function f(a) {
  return (total = a);
}
function g(a) {
  total = a;
  return total;
}
function h(a) {
  return total === a;
}
