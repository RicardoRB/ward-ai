final class T {
  static void foo(Object... a) {}

  void run() {
    foo(null);
  }
}

final class Grids {
  static void grid(int[]... rows) {}

  void run() {
    grid(null);
  }
}
