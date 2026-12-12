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

class NotAttached {
  void run() {
    try {
      work();
    } catch (Exception problem) {
      IllegalStateException wrapped = new IllegalStateException(problem.getMessage());
      throw wrapped;
    }
  }

  void work() {}
}
