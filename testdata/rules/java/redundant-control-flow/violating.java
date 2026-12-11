package demo;

final class Loops {
  void run(int n) {
    for (int i = 0; i < n; i++) {
      work(i);
      continue;
    }
  }

  void work(int i) {}
}
