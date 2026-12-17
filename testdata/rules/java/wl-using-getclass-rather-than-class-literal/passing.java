final class Sample {
  void run(Object lock, java.util.List<String> list, int n) throws Exception {
    synchronized (Sample.class) {
      list.clear();
    }
  }
}

final class QuotedJavaWlUsingGetclassRatherThanClassLiteral {
  // synchronized (getClass()) {
  private String quoted = "synchronized (getClass()) {";
}
