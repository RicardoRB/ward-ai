
const read = function () {
  return this.value;
}.bind(owner);
const keeps = (function () {
  return () => this.value;
}).bind(owner);
const partial = (function (a, b) {
  return a + b;
}).bind(null, 1);
const plain = function () {
  return 1;
};
// const x = (function () {}).bind(owner);
const text = '(function () {}).bind(owner)';
