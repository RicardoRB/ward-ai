





class Sample {
  static final String MESSAGE = "constant";

  void run(com.google.common.flogger.FluentLogger logger, String text) {
    logger.atInfo().log("literal");
    logger.atInfo().log("%s", text);
    logger.atInfo().log(MESSAGE);
  }

  static final String lower = "l";

  void constants(
      com.google.common.flogger.FluentLogger logger,
      @com.google.errorprone.annotations.CompileTimeConstant String given,
      boolean first) {
    final String local = "local";
    logger.atInfo().log(lower);
    logger.atInfo().log(Sample.lower);
    logger.atInfo().log(local);
    logger.atInfo().log(given);
    logger.atInfo().log(first ? "x" : "y");
  }
}
