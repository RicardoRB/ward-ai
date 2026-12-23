final class T {
  static void foo(Object... a) {}

  void run() {
    // ok
    foo((Object[]) null);
    foo(null, null);
  }
}

final class Primitives {
  static void chars(char... values) {}

  void run() {
    // only the array can be null
    chars(null);
  }
}
