final class Types {
  void check(Object value) {
    if (value instanceof String) {
      System.out.println(value);
    }
  }
}

final class QuotedJavaSimplifyConditional {
  // if (value != null && value instanceof String) {
  private String quoted = "if (value != null && value instanceof String) {";
}
