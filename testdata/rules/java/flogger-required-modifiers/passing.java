import com.google.common.flogger.FluentLogger;

class T {
    private static final FluentLogger logger = FluentLogger.forEnclosingClass();
    static final private FluentLogger other = FluentLogger.forEnclosingClass();
    private final Object o = Other.forEnclosingClass();
    // FluentLogger a = FluentLogger.forEnclosingClass();
    String s = "FluentLogger a = FluentLogger.forEnclosingClass();";
}
