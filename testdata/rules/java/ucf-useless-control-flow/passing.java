final class Check {
  void check(boolean flag) {
    if (flag) {
      return;
    }
  }
}

final class QuotedJavaUcfUselessControlFlow {
  // if (flag) {}
  private String quoted = "if (flag) {}";
}
