import com.google.common.flogger.FluentLogger;

class Service {
  private static final FluentLogger logger = FluentLogger.forEnclosingClass();

  void run(String user) {
    if (logger.atFine().isEnabled()) {
      String detail = describe(user);
      logger.atFine().log("user %s", detail);
    }
    // if (logger.atFine().isEnabled()) { logger.atFine().log("x"); } in a comment
    String text = "if (logger.atFine().isEnabled()) { logger.atFine().log(x); }";
  }

  String describe(String user) {
    return user;
  }
}
