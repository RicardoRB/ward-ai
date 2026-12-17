class Passing {
  int value;

  Passing(int value) {
    this.value = value;
  }

  abstract static class Base {
    void run() {}
  }

  enum Mode { ON }

  interface Api {}

  record Pair(int first, int second) {}
}
