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

final class Sealed {
  private int count;

  int next() {
    synchronized (getClass()) {
      return count++;
    }
  }

  Object nested() {
    return new Object() {
      void touch() {
        synchronized (this.getClass()) {
        }
      }
    };
  }
}

enum Single {
  ONE;

  void run() {
    synchronized (getClass()) {
    }
  }
}

record Pair(int left) {
  void run() {
    synchronized (getClass()) {
    }
  }
}

class Outer {
  private static final class Inner {
    void run() {
      synchronized (getClass()) {
      }
    }
  }
}
