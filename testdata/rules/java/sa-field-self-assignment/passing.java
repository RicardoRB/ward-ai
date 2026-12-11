final class Box {
  private int size;

  void reset() {
    this.size = 0;
  }
}

final class QuotedJavaSaFieldSelfAssignment {
  // this.size = this.size;
  private String quoted = "this.size = this.size;";
}
