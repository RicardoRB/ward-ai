function* gen() {
  return 1;
}
async function* noYield(a: boolean) {
  if (a) {
    return;
  }
}
const expression = function* () {
  return inner();
};
function* outer() {
  function* innerOnly() {
    yield* other();
  }
  return innerOnly;
}
