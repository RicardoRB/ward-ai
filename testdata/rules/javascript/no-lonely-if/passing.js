function f(a, b) {
  if (a) {
    return 1;
  } else if (b) {
    return 2;
  }
  if (a) {
    return 4;
  } else {
    const c = 1;
    if (b) {
      return c;
    }
  }
  if (a) {
    return 5;
  } else {
    if (b) {
      return 6;
    }
    return 7;
  }
}
