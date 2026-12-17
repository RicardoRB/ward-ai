final class Hashes {
  boolean stop() {
    return Thread.interrupted();
  }
}

final class QuotedJavaStiInterruptedOnCurrentthread {
  // return Thread.currentThread().interrupted();
  private String quoted = "return Thread.currentThread().interrupted();";
}
