package demo;

final class Flags {
  // a & b on booleans
  static final String TEXT = "a & b";

  boolean both(boolean a, boolean b) {
    return a && b;
  }

  int mask(int a, int b) {
    return a & b | 1;
  }
}
