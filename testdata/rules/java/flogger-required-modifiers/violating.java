import com.google.common.flogger.FluentLogger;

final class Service {
  static final FluentLogger shared = FluentLogger.forEnclosingClass();
  private final FluentLogger instance = FluentLogger.forEnclosingClass();
  private static FluentLogger mutable = FluentLogger.forEnclosingClass();
}
