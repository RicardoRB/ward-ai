final class Box {
  private int size;

  boolean same(int value, int other) {
    return value < other;
  }
}

final class QuotedJavaSaLocalSelfComparison {
  // return value < value;
  private String quoted = "return value < value;";
}
