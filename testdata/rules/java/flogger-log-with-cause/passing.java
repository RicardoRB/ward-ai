import com.google.common.flogger.FluentLogger;

final class Service {
  private static final FluentLogger logger = FluentLogger.forEnclosingClass();

  void run() {
    try {
      work();
    } catch (RuntimeException e) {
      logger.atWarning().withCause(e).log("failed");
    }
    try {
      work();
    } catch (IllegalStateException e) {
      cleanup();
    }
    logger.atInfo().log("done");
    String text = "catch (RuntimeException e) { logger.atWarning().log(\"failed\"); }";
    // catch (RuntimeException e) { logger.atWarning().log("failed"); }
  }
}
