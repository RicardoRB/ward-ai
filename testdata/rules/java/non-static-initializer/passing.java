class Counter {
  static {
    count = 0;
  }

  static int count;
}

final class QuotedJavaNonStaticInitializer {
  // {
  private String quoted = "{";
}
