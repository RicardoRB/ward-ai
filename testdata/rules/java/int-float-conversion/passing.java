class IntFloatPassing {
  double cast(int x) {
    return Math.scalb((double) x, 2);
  }

  double literal() {
    return Math.scalb(1, 2);
  }

  float exact(float f) {
    return Math.scalb(f, 2);
  }

  int noOverload(int a, int b) {
    return Math.abs(a - b);
  }

  float onlyFloat(int x) {
    return Float.sum(x, x);
  }

  long fromLong(long x) {
    return Math.round((double) x);
  }
}
