class Violating {
  void run(boolean bad) {
    if (bad) {
      throw new IllegalStateException();
    }
    throw new IllegalArgumentException();
  }
}
