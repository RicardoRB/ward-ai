// if (a) {} in a comment
const note = "if (a) {}";
if (a) {
  run();
}
try {
  run();
} catch (error) {}
function f() {}
const g = () => {};
class C {
  m() {}
}
