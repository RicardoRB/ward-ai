final class Box {
  private int size;

  boolean same(Box other) {
    return this.size == other.size;
  }
}

final class QuotedJavaSaFieldSelfComparison {
  // return this.size == this.size;
  private String quoted = "return this.size == this.size;";
}
