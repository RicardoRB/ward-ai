final class Check {
  boolean test(Object value) {
    return value instanceof String;
  }
}

final class QuotedJavaNpNullInstanceof {
  // return null instanceof String;
  private String quoted = "return null instanceof String;";
}
