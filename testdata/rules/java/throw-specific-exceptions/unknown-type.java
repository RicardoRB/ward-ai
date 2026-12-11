class Sample {
  void run(int v) {
    if (v < 0) {
      throw new RuntimeException("negative");
    }
    if (v > 9) {
      throw new java.lang.Exception("big");
    }
    throw new Error();
  }
}
