package demo;

final class Asserts {
  void a(int x) {
    if (x > 0) {
      return;
    }
    assert false;
  }

  void b() {
    assert false : "unreachable";
  }
}
