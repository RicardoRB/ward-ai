final class Service {
  void run() {
    try {
      work();
    } catch (RuntimeException e) {
      logger.atWarning().log("failed: %s", e);
    }
  }
}
