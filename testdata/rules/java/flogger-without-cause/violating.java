import com.google.common.flogger.FluentLogger;

final class Service {
  private static final FluentLogger logger = FluentLogger.forEnclosingClass();

  void run() {
    try {
      work();
    } catch (RuntimeException e) {
      logger.atWarning().log("failed: %s", e);
    }
  }
}
