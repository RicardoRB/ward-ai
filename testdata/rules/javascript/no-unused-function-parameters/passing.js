function foo(myVar) {
  console.log(myVar);
}
function withObjectSpread({ a, ...rest }) {
  return rest;
}
const ifRead = (flag) => {
  if (flag) {
    return 1;
  }
};
const nestedRead = (level) => {
  return () => level;
};
const defaultRead = (seed) => {
  const { value = seed } = {};
  return value;
};
const whileRead = (count) => {
  while (count) {
    count -= 1;
  }
};
const ternaryRead = (flag) => (flag ? 1 : 0);
const pairValue = (key, value) => value;
function lastOfThree(a, b, c) {
  return c;
}
const defaultsBeforeUsed = (a = 1, b = 2, c) => c;
const destructuredBeforeUsed = ({ a }, [b], c) => c;
const plainBeforeDestructured = (a, { b }) => b;
console.log(pairValue, lastOfThree, defaultsBeforeUsed, destructuredBeforeUsed, plainBeforeDestructured);
console.log(ifRead, nestedRead, defaultRead, whileRead, ternaryRead);
