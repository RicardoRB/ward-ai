import com.google.common.flogger.FluentLogger;

final class Service {
  private static final FluentLogger logger = FluentLogger.forEnclosingClass();
  final static private FluentLogger other = FluentLogger.forEnclosingClass();
  private final java.util.logging.Logger plain = java.util.logging.Logger.getLogger("x");
  // static final FluentLogger shared = FluentLogger.forEnclosingClass();
  static final String text = "FluentLogger shared = FluentLogger.forEnclosingClass()";
}
