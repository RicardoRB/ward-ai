import com.google.common.flogger.FluentLogger;

class T {
    private static final FluentLogger logger = FluentLogger.forEnclosingClass();

    void f() {
        try {
            work();
        } catch (Exception e) {
            logger.atWarning().withCause(e).log("Failed!");
        }
        try {
            work();
        } catch (Exception e) {
            // logger.atWarning().log("Failed!");
            String text = "logger.atWarning().log(\"Failed!\")";
            other.log("Failed!");
        }
        logger.atInfo().log("started");
    }
}
