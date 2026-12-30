class Sample {
  void run(com.google.common.flogger.FluentLogger logger, String text) {
    logger.atInfo().log(text);
  }
}

class Near {
  String changing = "c";

  void run(com.google.common.flogger.FluentLogger logger, String given, boolean first) {
    String local = "a";
    local = given;
    logger.atInfo().log(local);
    logger.atInfo().log(first ? "x" : given);
    logger.atInfo().log(changing);
  }
}

class OtherParameter {
  void run(com.google.common.flogger.FluentLogger logger, String message) {
    Object o =
        new Object() {
          void set(@CompileTimeConstant String message) {}
        };
    logger.atInfo().log(message);
  }
}

class Shadowed {
  static final String MESSAGE = "constant";
  static String CHANGING = "c";

  void parameter(com.google.common.flogger.FluentLogger logger, String MESSAGE) {
    logger.atInfo().log(MESSAGE);
  }

  void mutable(com.google.common.flogger.FluentLogger logger) {
    logger.atInfo().log(CHANGING);
  }
}
