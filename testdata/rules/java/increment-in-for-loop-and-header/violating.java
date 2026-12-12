package demo;

final class Loops {
  void run(int n) {
    for (int i = 0; i < n; i++) {
      if (skip(i)) {
        i++;
      }
    }
  }

  boolean skip(int i) {
    return i > 3;
  }
}
