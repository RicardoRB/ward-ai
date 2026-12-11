package demo;

final class Switches {
  // break; is needed in the old form
  static final String TEXT = "break;";

  void run(int x) {
    switch (x) {
      case 1 -> {
        work();
      }
      default -> work();
    }
    switch (x) {
      case 2:
        work();
        break;
      default:
        work();
    }
  }

  void work() {}
}
