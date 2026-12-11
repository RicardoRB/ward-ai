class Violating {
  void run() {
    try {
      work();
    } catch (Exception problem) {
      throw new IllegalStateException(problem.getMessage());
    }
  }

  void work() {}
}
