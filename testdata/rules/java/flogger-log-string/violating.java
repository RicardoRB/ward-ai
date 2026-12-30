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
