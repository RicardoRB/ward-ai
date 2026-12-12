import com.google.common.flogger.FluentLogger;

class T {
    private static final FluentLogger logger = FluentLogger.forEnclosingClass();

    void f() {
        try {
            work();
        } catch (Exception e) {
            logger.atWarning().withCause(e).log("Unexpected exception");
            logger.atWarning().log("Unexpected exception [%s]: %s", e.getClass(), e.getMessage());
            logger.atWarning().log("count %s", count);
            // logger.atWarning().log("Unexpected exception: %s", e);
            String s = "logger.atWarning().log(\"x: %s\", e)";
            other.log("Unexpected exception: %s", e);
        }
    }
}
