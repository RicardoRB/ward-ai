class CallsPassing {
  void run(int count) {
    f(/* exclusive= */ false);
    g(1, "a", 2);
    h(1, 2); // second
    int x = (count /* total */) + 1;
    if (count /* total */ > 1) {
      f(true);
    }
  }

  void f(boolean exclusive /* flag */) {}

  void g(int a, String b, int c) {}

  void h(int a, int b) {}
}
