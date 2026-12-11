class Passing {
  void run() {
    try {
      work();
    } catch (Exception problem) {
      throw new IllegalStateException("work failed", problem);
    }
  }

  void other(Exception problem) {
    throw new IllegalStateException(problem.getMessage());
  }

  void third() {
    try {
      work();
    } catch (Exception problem) {
      throw new IllegalStateException(problem);
    }
  }

  void work() {}
}
