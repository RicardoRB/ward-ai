function foo(myVar) {
  console.log('foo');
}
new Promise((accept, reject) => {
  window.setTimeout(accept, 1000);
});
function twice(p) {
  var p;
}
const blockUnused = (flag) => {
  return 1;
};
const keepFirst = (first, second) => first;
const allUnused = (x, y) => 1;
