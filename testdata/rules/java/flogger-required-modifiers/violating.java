import com.google.common.flogger.FluentLogger;

class T {
    private FluentLogger a = FluentLogger.forEnclosingClass();
    static final FluentLogger b = FluentLogger.forEnclosingClass();
    private static FluentLogger c = FluentLogger.forEnclosingClass();
}
