final class T {
  void run(java.util.List<String> a, java.util.Random r, int n) {
    Object x = Thread.ofVirtual().name("worker-", 0);
  }
}

final class QuotedJavaThreadBuilderNameWithPlaceholder {
  // Object x = Thread.ofVirtual().name("worker-%d");
  private String quoted = "Object x = Thread.ofVirtual().name(\"worker-%d\");";
}

class Percent {
  void f() {
    Thread.ofVirtual().name("100%");
  }
}
