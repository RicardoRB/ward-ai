final class Checks {
  void run(Object arg) {
    throw new IllegalArgumentException("invalid arg: %s");
  }

  void count() {
    throw new IllegalStateException("count %d");
  }

  void fail() {
    throw new AssertionError("%s");
  }
}
