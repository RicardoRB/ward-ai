import com.google.common.flogger.FluentLogger;

class T {
    private static final FluentLogger logger = FluentLogger.forEnclosingClass();

    void f(String name, int count) {
        logger.atInfo().log("user {0} signed in", name);
        logger.atInfo().log("count {1,number}");
        logger.atInfo().log("{0}");
    }
}
