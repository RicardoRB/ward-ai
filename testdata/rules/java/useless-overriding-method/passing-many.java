class Base {
  void configure(int a, int b, int c, int d, int e, int f) {}
}

final class Child extends Base {
  void configure(int a, int b, int c, int d, int e, int f) {
    super.configure(a, b, c, d, f, e);
  }
}
