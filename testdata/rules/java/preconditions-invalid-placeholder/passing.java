final class T {
  void run(java.util.List<String> a, java.util.Random r, int n) {
    Preconditions.checkArgument(n > 0, "n is %s", n);
  }
}

final class QuotedJavaPreconditionsInvalidPlaceholder {
  // Preconditions.checkArgument(n > 0, "n is %d", n);
  private String quoted = "Preconditions.checkArgument(n > 0, \"n is %d\", n);";
}
