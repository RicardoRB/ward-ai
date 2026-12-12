import com.google.common.flogger.FluentLogger;

class Service {
  private static final FluentLogger logger = FluentLogger.forEnclosingClass();

  void run(Object user, int id) {
    logger.atInfo().log("user %s", user.toString());
    logger.atInfo().log("id %s of %s", String.valueOf(id), user);
  }
}
