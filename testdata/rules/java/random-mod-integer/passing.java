final class T {
  void run(java.util.List<String> a, java.util.Random r, int n) {
    int x = r.nextInt(n);
  }
}

final class QuotedJavaRandomModInteger {
  // int x = r.nextInt() % n;
  private String quoted = "int x = r.nextInt() % n;";
}
