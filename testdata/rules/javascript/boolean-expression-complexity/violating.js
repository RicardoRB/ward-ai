function check(a, b, c, d, e) {
  if (a && b || c && d || e) {
    return true;
  }
  return !(a || b || c || d || e);
}
