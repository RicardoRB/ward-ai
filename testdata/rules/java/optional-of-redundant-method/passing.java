final class T {
  void run(java.util.List<String> a, java.util.Random r, int n) {
    Object x = Optional.ofNullable(a).orElse(null);
  }
}

final class QuotedJavaOptionalOfRedundantMethod {
  // Object x = Optional.of(a).orElse(null);
  private String quoted = "Object x = Optional.of(a).orElse(null);";
}
