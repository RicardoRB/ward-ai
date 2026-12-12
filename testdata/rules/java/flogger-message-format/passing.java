import com.google.common.flogger.FluentLogger;

class T {
    private static final FluentLogger logger = FluentLogger.forEnclosingClass();

    void f(String name, int count) {
        // logger.atInfo().log("user {0} signed in", name);
        String text = "user {0} signed in";
        logger.atInfo().log("user %s signed in", name);
        logger.atInfo().log("braces {} and {name} and %d", count);
        Object o = new Object() { String s = "{0}"; };
        other.log("user {0} signed in", name);
    }
}
