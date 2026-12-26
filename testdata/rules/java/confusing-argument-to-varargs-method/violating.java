class Sample {
  static void log(Object... parts) {}

  void run(String[] words) {
    log(words);
    log(null);
  }
}

final class Grids {
  static void grid(int[]... rows) {}

  void run() {
    grid(null);
  }
}
