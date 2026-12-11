final class Literals {
  boolean same(final String value) {
    return "ward".equals(value);
  }
}

final class QuotedJavaStringLiteralEquality {
  // return value == "ward";
  private String quoted = "return value == \"ward\";";
}
