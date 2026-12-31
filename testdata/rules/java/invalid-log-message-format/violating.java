class Sample {
  void run(org.slf4j.Logger logger, int a) {
    logger.info("{} and {}", a);
    logger.info("nothing", a);
  }
}

class Misformatting {
  private static final org.apache.logging.log4j.Logger LOG =
      org.apache.logging.log4j.LogManager.getFormatterLogger(Misformatting.class);

  void run(int a, String b) {
    LOG.info("%s has %d rows", b);
    LOG.info("plain text", a);
  }
}

class Plainly {
  private static final org.apache.logging.log4j.Logger LOG =
      org.apache.logging.log4j.LogManager.getLogger(Plainly.class);

  void run(String b) {
    LOG.info("%s", b); // hit
  }
}

class Indexed {
  private static final org.apache.logging.log4j.Logger LOG =
      org.apache.logging.log4j.LogManager.getFormatterLogger(Indexed.class);

  void run(String a) {
    LOG.info("%2$s", a);
    LOG.info("%q", a);
    LOG.info("%<s");
  }
}
