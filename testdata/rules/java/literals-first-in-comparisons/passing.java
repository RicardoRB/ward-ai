final class Mode {
  boolean isFast(String mode) {
    return "fast".equals(mode);
  }
}

final class QuotedJavaLiteralsFirstInComparisons {
  // return mode.equals("fast");
  private String quoted = "return mode.equals(\"fast\");";
}

final class BothLiterals {
  boolean same() {
    return "left".equals("right");
  }
}
