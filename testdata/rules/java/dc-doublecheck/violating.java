final class Sample {
  void run(Object lock, java.util.List<String> list, int n) throws Exception {
    if (lock == null) {
      synchronized (list) {
        if (lock == null) {
          lock = new Object();
        }
      }
    }
  }
}

final class Eager {
  private Object instance;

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
