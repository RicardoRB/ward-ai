class Calls {
  void run() {
    f(false /* exclusive */);
    g(1, "a" /* name */, 2);
    h(1 /* first */, 2);
  }

  void f(boolean exclusive) {}

  void g(int a, String b, int c) {}

  void h(int a, int b) {}
}
