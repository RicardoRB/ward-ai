import com.google.common.flogger.FluentLogger;

class T {
    private static final FluentLogger logger = FluentLogger.forEnclosingClass();

    void f() {
        try {
            work();
        } catch (Exception e) {
            logger.atWarning().log("Failed!");
        }
        try {
            work();
        } catch (RuntimeException e) {
            logger.atSevere().atMostEvery(1, java.util.concurrent.TimeUnit.MINUTES).log("Failed %s", 1);
        }
    }
}
