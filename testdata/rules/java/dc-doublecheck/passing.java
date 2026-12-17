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
