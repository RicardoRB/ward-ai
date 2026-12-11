final class Check {
  boolean ok(String text) {
    return text != null && text.isEmpty();
  }
}

final class QuotedJavaNsDangerousNonShortCircuit {
  // return text != null & text.isEmpty();
  private String quoted = "return text != null & text.isEmpty();";
}
