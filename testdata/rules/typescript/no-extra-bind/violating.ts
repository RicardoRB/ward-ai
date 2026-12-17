
const read = (function () {
  return 1;
}).bind(owner);
const arrow = (() => 2).bind(owner);
const named = function () {
  return helper();
}.bind(owner);
