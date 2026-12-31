






class Sample {
  void run(org.slf4j.Logger logger, int a, Exception e) {
    logger.info("{}", a);
    logger.info("{} failed", a, e);
    logger.info("plain");
  }
}

class Formatting {
  private static final org.apache.logging.log4j.Logger LOG =
      org.apache.logging.log4j.LogManager.getFormatterLogger(Formatting.class);

  void run(int a, String b) {
    LOG.info("%s has %d rows, 100%% sure%n", b, a);
    LOG.info("%1$s and %1$s", b);
    LOG.info("%2$s %1$s %<s", b, a);
    LOG.info("%,d rows at %tY", a, a);
  }
}
