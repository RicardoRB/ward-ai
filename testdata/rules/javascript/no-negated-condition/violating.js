function f(a, b) {
  if (!a) {
    return 1;
  } else {
    return 2;
  }
}
function g(a, b) {
  if (a !== b) {
    return 1;
  } else {
    return 2;
  }
}
const h = (a) => (!a ? 1 : 2);
const i = (a, b) => (a != b ? 1 : 2);
