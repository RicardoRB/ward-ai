final class NestedBlocksPassing {
  static {
    System.out.println("init");
  }
  void run(boolean a) {
    if (a) {
      run(a);
    }
  }
}

final class TryPassing {
  boolean f(String s) {
    try {
      s.length();
      return true;
    } catch (IllegalStateException e) {
      return false;
    } finally {
      s.length();
    }
  }

  void g(Object o) {
    synchronized (o) {
      o.hashCode();
    }
    Runnable r = () -> {
      o.hashCode();
    };
  }
}
