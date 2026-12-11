final class Failing {
  void fail() {
    throw new IllegalStateException("failed");
  }
}

final class QuotedJavaThrowNull {
  // throw null;
  private String quoted = "throw null;";
}
