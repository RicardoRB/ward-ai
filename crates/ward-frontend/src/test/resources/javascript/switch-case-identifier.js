const A = 1, B = 2, C = 3;
function f(x) {
  switch (x) {
    case A: g();
    case B: g();
    case C: return 1;
  }
  outer: for (;;) { break outer; }
}
