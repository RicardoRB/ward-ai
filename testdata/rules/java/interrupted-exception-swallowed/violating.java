class Violating {
  void run() {
    try {
      Thread.sleep(10);
    } catch (InterruptedException e) {
      System.out.println("woken");
    }
    try {
      Thread.sleep(10);
    } catch (java.io.IOException | InterruptedException e) {
    }
  }
}
