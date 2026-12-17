package demo;

final class Casts {
  // (long) 1 is written 1L
  static final String TEXT = "(long) 1";

  long a = 1L;
  long b = (long) 1L;
  double c = (double) 1;

  long widen(int value) {
    return (long) value;
  }
}
