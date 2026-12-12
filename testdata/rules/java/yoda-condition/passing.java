package demo;

final class Checks {
  // 1 == x is how the old style spells it
  static final String TEXT = "1 == x";

  boolean a(int x) {
    return x == 1;
  }

  boolean b(String s) {
    return s != null && 1 == 1;
  }

  boolean c(int x, int y) {
    return x == y;
  }
}
