import com.google.common.flogger.FluentLogger;

final class Service {
  private static final FluentLogger logger = FluentLogger.forEnclosingClass();

  void run(String name, int a) {
    logger.atInfo().log("started %s", name);
    logger.atInfo().log("braces {} and {name} stay as they are");
    logger.atInfo().log("count %d", a);
    String text = "log(\"started {0}\")";
    // logger.atInfo().log("started {0}", name);
  }
}
