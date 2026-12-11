class Flags {
  void run(boolean flag) {
    if (flag) {
      cleanup();
    }
  }

  void cleanup() {}
}

final class QuotedJavaUnconditionalIfStatement {
  // if (true) {
  private String quoted = "if (true) {";
}
