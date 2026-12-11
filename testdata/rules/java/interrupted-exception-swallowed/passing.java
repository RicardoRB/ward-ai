class Passing {
  void restore() {
    try {
      Thread.sleep(10);
    } catch (InterruptedException e) {
      Thread.currentThread().interrupt();
    }
  }

  void rethrow() throws InterruptedException {
    try {
      Thread.sleep(10);
    } catch (InterruptedException e) {
      throw e;
    }
  }

  void wrap() {
    try {
      Thread.sleep(10);
    } catch (InterruptedException e) {
      throw new IllegalStateException(e);
    }
  }

  void other() {
    try {
      Thread.sleep(10);
    } catch (RuntimeException e) {
      System.out.println("failed");
    }
  }

  // catch (InterruptedException e) { }
  String note = "catch (InterruptedException e) { }";
}
