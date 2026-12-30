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
