import com.google.common.flogger.FluentLogger;

class Service {
  private static final FluentLogger logger = FluentLogger.forEnclosingClass();

  void run() {
    logger.atWarning().withCause(new RuntimeException("where")).log("failed");
  }
}
