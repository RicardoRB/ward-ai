import com.google.common.flogger.FluentLogger;

final class Service {
  private static final FluentLogger logger = FluentLogger.forEnclosingClass();

  void run(Object other) {
    try {
      work();
    } catch (RuntimeException e) {
      logger.atWarning().withCause(e).log("failed");
      logger.atWarning().log("failed: %s", e.getMessage());
      logger.atWarning().log("other: %s", other);
    }
    String text = "logger.atWarning().log(\"failed: %s\", e);";
    // logger.atWarning().log("failed: %s", e);
  }
}
