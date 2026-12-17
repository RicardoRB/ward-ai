class Violating {
  void run() {
    try {
      work();
    } catch (RuntimeException problem) {
      work();
    }
    try {
      work();
    } catch (IllegalStateException | IllegalArgumentException problem) {
      System.out.println("failed");
    }
  }

  void work() {}
}
