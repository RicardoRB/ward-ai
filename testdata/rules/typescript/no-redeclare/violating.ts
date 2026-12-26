var a = 1;
var a = 2;
function g(p) {
  var p;
}
var b = 1;
var b;
var Object = 1; // not a built-in redeclaration: the export makes this file a module
type Twice = string;
type Twice = number;
const Pair = 1;
class Pair {}
export const run = function inner() {
  var x = 1;
  var x = 2;
  return x;
};
function sameScope() {}
var sameScope = 1;
