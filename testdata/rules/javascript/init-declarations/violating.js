
let count;
var name, total = 1;
function f() {
  let result;
  try {
    result = work();
  } catch (error) {
    result = null;
  }
  return result;
}
