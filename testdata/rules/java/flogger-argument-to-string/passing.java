import com.google.common.flogger.FluentLogger;

class Service {
  private static final FluentLogger logger = FluentLogger.forEnclosingClass();

  void run(Object user, int id) {
    logger.atInfo().log("user %s", user);
    logger.atInfo().log("id %d", id);
    String text = user.toString();
    // logger.atInfo().log("user %s", user.toString()) in a comment
    String quoted = "logger.atInfo().log(\"user %s\", user.toString())";
  }
}
