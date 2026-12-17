package demo;

final class Jobs {
  // return; ends the method
  static final String TEXT = "return;";

  void run(boolean stop) {
    if (stop) {
      return;
    }
    work();
  }

  int count() {
    return 1;
  }

  void work() {}
}
