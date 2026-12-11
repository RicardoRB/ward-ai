// if (x) { if (y) { if (z) {} } } in a comment
const note = "if (x) { if (y) { if (z) {} } }";
function a(x, y, z) {
  if (x) {
    if (y) {
      run();
    }
  } else if (y) {
    if (z) {
      run();
    }
  } else if (z) {
    run();
  }
}
function b(x) {
  if (x) {
    const inner = (y) => {
      if (y) {
        run();
      }
    };
    inner(x);
  }
}
