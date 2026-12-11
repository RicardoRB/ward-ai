class NullsOk {
  boolean good(Object a) {
    return a == null;
  }
}

final class QuotedJavaRcnRedundantComparisonTwoNullValues {
  // return null == null;
  private String quoted = "return null == null;";
}
