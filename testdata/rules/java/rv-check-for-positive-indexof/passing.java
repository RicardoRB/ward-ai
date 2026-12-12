final class Check {
  boolean has(String text, String part) {
    return text.indexOf(part) >= 0;
  }
}

final class QuotedJavaRvCheckForPositiveIndexof {
  // return text.indexOf(part) > 0;
  private String quoted = "return text.indexOf(part) > 0;";
}
