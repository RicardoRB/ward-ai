for (let i = 0; i < 3; i++) {
  funcs[i] = function () {
    return i;
  };
}
for (const x of list) {
  run(() => x);
}
const limit = 3;
for (var m = 0; m < limit; m++) {
  run(() => limit);
}
for (var n = 0; n < 2; n++) {
  (function () {
    return n;
  })();
}
var never = 1;
for (let q = 0; q < 2; q++) {
  run(() => never);
}
var a = function () {};
for (var z = 10; z; z--) {
  a();
}
let handle = null;
for (var round = 10; round; round--) {
  using handle = open(round);
  register(function () {
    return handle;
  });
}
