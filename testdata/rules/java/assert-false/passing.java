package demo;

final class Asserts {
  // assert false; is a placeholder
  static final String TEXT = "assert false;";

  void a(int x) {
    assert x > 0;
  }

  void b() {
    throw new AssertionError("unreachable");
  }
}
