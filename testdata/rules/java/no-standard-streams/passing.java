final class Reporter {
  void report(final String message) {
    log.info(message);
  }
}

final class QuotedJavaNoStandardStreams {
  // System.err.println(message);
  private String quoted = "System.err.println(message);";
}
