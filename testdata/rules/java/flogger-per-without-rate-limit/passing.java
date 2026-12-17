import com.google.common.flogger.FluentLogger;
import java.util.concurrent.TimeUnit;

class Service {
  private static final FluentLogger logger = FluentLogger.forEnclosingClass();

  void run(String user) {
    logger.atInfo().atMostEvery(1, TimeUnit.MINUTES).per(user).log("seen");
    logger.atInfo().every(100).log("often");
    // logger.atInfo().per(user).log("seen") in a comment
    String text = "logger.atInfo().per(user).log(\"seen\")";
  }
}
