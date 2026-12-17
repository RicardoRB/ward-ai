final class T {
  void run(java.util.List<String> a, java.util.Random r, int n) {
    boolean b = a.addAll(java.util.List.of());
  }
}

final class QuotedJavaModifyingCollectionWithItself {
  // boolean b = a.addAll(a);
  private String quoted = "boolean b = a.addAll(a);";
}
