final class T {
  void run(java.util.List<String> a, java.util.Random r, int n) {
    Object x = Arrays.asList(1);
  }
}

final class QuotedJavaMisleadingEmptyVarargs {
  // Object x = Arrays.asList();
  private String quoted = "Object x = Arrays.asList();";
}
