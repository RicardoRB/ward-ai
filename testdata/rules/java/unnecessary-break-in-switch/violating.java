package demo;

final class Switches {
  void run(int x) {
    switch (x) {
      case 1 -> {
        work();
        break;
      }
      default -> work();
    }
  }

  void work() {}
}
