function check(a: boolean, b: boolean, c: boolean, d: boolean, e: boolean): boolean {
  if (a && b || c && d || e) {
    return true;
  }
  return !(a || b || c || d || e);
}
