import com.google.common.flogger.FluentLogger;

class Service {
  private static final FluentLogger logger = FluentLogger.forEnclosingClass();

  void run(String user, int count) {
    logger.atInfo().log("user %s done", user);
    logger.atInfo().log("fixed text");
    logger.atInfo().log(String.valueOf(count + 1));
    // logger.atInfo().log("user " + user) in a comment
    String text = "logger.atInfo().log(\"user \" + user)";
  }
}
