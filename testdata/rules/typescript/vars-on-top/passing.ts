"use strict";
var a = 1;
var b = 2;
run(a, b);
let c = 3;
function g() {
  var x = 1;
  return x;
}
// run(); var d = 1;
const quoted1032 = "run(); var d = 1;";
const templated1032 = `run(); var d = 1;`; // ward #1032
function lead() {
  const first = 1;
  let next = 2;
  var tail = first + next;
  return tail;
}
