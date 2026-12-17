import com.google.common.flogger.FluentLogger;

class Service {
  private static final FluentLogger logger = FluentLogger.forEnclosingClass();

  void run(String user) {
    if (logger.atFine().isEnabled()) {
      logger.atFine().log("user %s", user);
    }
    if (logger.atInfo().isEnabled()) logger.atInfo().log("done");
  }
}
