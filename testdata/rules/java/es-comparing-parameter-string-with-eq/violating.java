class Sample {
  boolean same(String a, String b) {
    return a == b;
  }

  boolean differ(String a, String b) {
    return a != b;
  }
}

class Flags {
  private static final String DEFAULT = "on";

  boolean literal(String text) {
    return text == DEFAULT;
  }

  int nothingCompared(String left, String right) {
    if (left == right) return 0;
    return 1;
  }

  boolean bothPresent(String left, String right) {
    if (left != null && right != null) return left == right;
    return false;
  }

  boolean comparedBefore(String left, String right) {
    return left.equals(right) || left == right;
  }
}
