final class Sample {
  void run(Object lock) {
    try {
      lock.notify();
    } catch (RuntimeException e) {
      throw e;
    }
  }
  String wardText190 = "catch (IllegalMonitorStateException e) {}";
  // catch (IllegalMonitorStateException e) {}
}
