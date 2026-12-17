class Cleanup {
  int close() {
    try {
      return 1;
    } finally {
      cleanup();
    }
  }

  void cleanup() {}
}

final class QuotedJavaReturnFromFinallyBlock {
  // return 2;
  private String quoted = "return 2;";
}
