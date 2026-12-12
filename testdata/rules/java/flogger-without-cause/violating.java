import com.google.common.flogger.FluentLogger;

class T {
    private static final FluentLogger logger = FluentLogger.forEnclosingClass();

    void f() {
        try {
            work();
        } catch (Exception e) {
            logger.atWarning().log("Unexpected exception: %s", e);
        }
        try {
            work();
        } catch (java.io.IOException failure) {
            logger.atSevere().log("failed: %s", ioException);
        }
    }
}
