import com.google.common.flogger.FluentLogger;

final class Service {
  private static final FluentLogger logger = FluentLogger.forEnclosingClass();

  void run(String name, int a, int b) {
    logger.atInfo().log("started {0}", name);
    logger.atWarning().log("count {1} of {2}", a, b);
  }
}
