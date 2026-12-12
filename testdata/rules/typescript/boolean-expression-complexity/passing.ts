function check(a: boolean, b: boolean, c: boolean, d: boolean): boolean {
  if (a && b || c && d) {
    return true;
  }
  const first = a && b && c && d;
  const second = (a || b) === (c || d);
  call(a && b && c, b || c || d);
  return "a && b && c && d && e" === "" || a;
  // a && b && c && d && e;
}
