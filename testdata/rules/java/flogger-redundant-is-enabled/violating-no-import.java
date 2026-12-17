class Service {
  void run() {
    if (logger.atFine().isEnabled()) {
      logger.atFine().log("x");
    }
  }
}
