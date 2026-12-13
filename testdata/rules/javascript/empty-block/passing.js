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
if (c) {
  // nothing to do
}
if (d) {
  /* intentionally empty */
}
switch (e) {
  default: {
    // fall through to the caller
  }
}
