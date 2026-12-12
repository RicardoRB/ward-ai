// if (x) return true; else return false; in a comment
const note = "if (x) return true; else return false;";
function a(x) {
  if (x) return 1;
  else return 2;
}
function b(x) {
  if (x) {
    log();
    return true;
  } else {
    return false;
  }
}
function c(x) {
  return x > 1;
}
