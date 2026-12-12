final class Sample {
  boolean done;
  void run() {
    while (!done) {
      Thread.onSpinWait();
    }
  }
}

final class QuotedJavaSpSpinOnField {
  // while (!done) {
  private String quoted = "while (!done) {";
}
