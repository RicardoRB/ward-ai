class Service {
  void run() {
    logger.atWarning().withCause(new RuntimeException("where")).log("failed");
  }
}
