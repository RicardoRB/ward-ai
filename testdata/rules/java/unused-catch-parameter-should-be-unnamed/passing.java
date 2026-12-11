class Passing {
  void run() {
    try {
      work();
    } catch (RuntimeException _) {
      work();
    }
    try {
      work();
    } catch (RuntimeException problem) {
      System.out.println(problem);
    }
    try {
      work();
    } catch (final RuntimeException problem) {
      throw new IllegalStateException(problem);
    }
  }

  void work() {}
}
