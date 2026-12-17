final class Check {
  int count;

  void reset() {
    this.count = 0;
  }
}

final class QuotedJavaSaFieldDoubleAssignment {
  // this.count = this.count = 0;
  private String quoted = "this.count = this.count = 0;";
}
