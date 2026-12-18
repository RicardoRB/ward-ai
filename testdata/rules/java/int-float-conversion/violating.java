class IntFloat {
  double scaled(int x) {
    return Math.scalb(x, 2);
  }

  long rounded(int x) {
    return Math.round(x);
  }
}
