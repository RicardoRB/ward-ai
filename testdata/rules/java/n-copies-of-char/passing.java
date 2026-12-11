final class T {
  void run(java.util.List<String> a, java.util.Random r, int n) {
    Object x = Collections.nCopies(n, 'c');
  }
}

final class QuotedJavaNCopiesOfChar {
  // Object x = Collections.nCopies('c', n);
  private String quoted = "Object x = Collections.nCopies('c', n);";
}
