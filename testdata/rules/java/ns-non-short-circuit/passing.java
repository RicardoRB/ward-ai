final class Check {
  boolean both(int low, int high) {
    return low > 0 && high > 0;
  }
}

final class QuotedJavaNsNonShortCircuit {
  // return low > 0 & high > 0;
  private String quoted = "return low > 0 & high > 0;";
}
