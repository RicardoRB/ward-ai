import com.google.common.flogger.FluentLogger;

class Service {
  private static final FluentLogger logger = FluentLogger.forEnclosingClass();

  void run(String user, int count) {
    logger.atInfo().log("user " + user + " done");
    logger.atWarning().log(count + " items for " + user);
  }
}
