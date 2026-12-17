final class Check {
  boolean check(Object other) {
    return other == null;
  }
}

final class QuotedJavaRcnRedundantNullcheckOfNonnullValue {
  // return this == null;
  private String quoted = "return this == null;";
}
