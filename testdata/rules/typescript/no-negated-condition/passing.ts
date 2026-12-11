function f(a, b) {
  if (!a) {
    return 1;
  }
  if (a !== b) {
    return 2;
  } else if (b) {
    return 3;
  }
  if (a) {
    return 4;
  } else {
    return 5;
  }
}
const h = (a) => (a ? 1 : 2);
const i = (a, b) => (a === b ? 1 : 2);
