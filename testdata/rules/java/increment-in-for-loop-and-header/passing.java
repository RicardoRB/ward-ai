package demo;

final class Loops {
  // i++ in the body and in the header
  static final String TEXT = "i++";

  void run(int n) {
    int hits = 0;
    for (int i = 0; i < n; i++) {
      if (skip(i)) {
        hits++;
      }
    }
  }

  boolean skip(int i) {
    return i > 3;
  }
}
