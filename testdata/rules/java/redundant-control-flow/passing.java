package demo;

final class Loops {
  // continue; at the end of the body
  static final String TEXT = "continue;";

  void run(int n) {
    for (int i = 0; i < n; i++) {
      if (i == 3) {
        continue;
      }
      work(i);
    }
  }

  void work(int i) {}
}
