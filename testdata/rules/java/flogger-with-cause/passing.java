import com.google.common.flogger.FluentLogger;

class Service {
  private static final FluentLogger logger = FluentLogger.forEnclosingClass();

  void run(Exception e) {
    logger.atWarning().withCause(e).log("failed");
    // logger.atWarning().withCause(new RuntimeException()) in a comment
    String text = "logger.atWarning().withCause(new RuntimeException())";
  }
}
