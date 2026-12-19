class Sample {
  void run() {
    configure(1, /* verbose= */ true);
    flag(true);
  }

  void configure(int size, boolean verbose) {}

  void flag(boolean on) {}
}
