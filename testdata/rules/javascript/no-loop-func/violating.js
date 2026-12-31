var funcs = [];
for (var i = 0; i < 3; i++) {
  funcs[i] = function () {
    return i;
  };
}
let foo = 0;
for (let k = 0; k < 3; ++k) {
  setTimeout(() => console.log(foo));
  foo += 1;
}
var j = 0;
while (j < 5) {
  const a = () => j;
  a();
  j++;
}

