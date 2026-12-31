final class Sample {
  void run(Object lock, java.util.List<String> list, int n) throws Exception {
    synchronized (list) {
      if (lock == null) {
        lock = new Object();
      }
    }
  }
  String wardText67 = "if (a == null) { synchronized (this) { if (a == null) { a = 1; } } }";
  // if (a == null) { synchronized (this) { if (a == null) { a = 1; } } }
}

final class Lazy {
  private volatile Object instance;

  Object get() {
    if (instance == null) {
      synchronized (this) {
        if (instance == null) {
          instance = new Object();
        }
      }
    }
    return instance;
  }
}
