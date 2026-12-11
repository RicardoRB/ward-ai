class Stamp {
  Object now() {
    return java.time.Instant.now();
  }
}

final class QuotedJavaReplaceJavaUtilDate {
  // return new java.util.Date();
  private String quoted = "return new java.util.Date();";
}
