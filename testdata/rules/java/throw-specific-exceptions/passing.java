class Sample {
  void run(int v) {
    if (v < 0) {
      throw new IllegalArgumentException("negative");
    }
    RuntimeException saved = new RuntimeException("kept");
    log(saved);
    throw new IllegalStateException("x");
  }

  // throw new RuntimeException("c");
  String text = "throw new RuntimeException()";

  void log(Exception e) {}
}
