final class Box {
  private int size;

  int less() {
    return this.size - 1;
  }
}

final class QuotedJavaSaFieldSelfComputation {
  // return this.size - this.size;
  private String quoted = "return this.size - this.size;";
}
