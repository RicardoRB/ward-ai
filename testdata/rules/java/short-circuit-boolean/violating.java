package demo;

final class Flags {
  boolean both(boolean a, boolean b) {
    return a & b;
  }

  boolean either(boolean a, Boolean b) {
    return a | b;
  }
}
