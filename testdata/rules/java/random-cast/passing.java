final class T {
  void run(java.util.List<String> a, java.util.Random r, int n) {
    int x = (int) (r.nextDouble() * 10);
  }
}

final class QuotedJavaRandomCast {
  // int x = (int) r.nextDouble();
  private String quoted = "int x = (int) r.nextDouble();";
}
