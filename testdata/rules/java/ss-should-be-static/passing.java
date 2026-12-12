final class Sample {
  static final int LIMIT = 10;
}

final class QuotedJavaSsShouldBeStatic {
  // final int limit = 10;
  private String quoted = "final int limit = 10;";
}
