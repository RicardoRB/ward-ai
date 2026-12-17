package demo;

final class Checks {
  // x == true adds nothing
  static final String TEXT = "x == true";

  boolean a(boolean x) {
    return x;
  }

  boolean b(boolean flag) {
    return !flag;
  }

  boolean c(boolean x, boolean y) {
    return x == y;
  }

  boolean d() {
    return true == false;
  }
}
