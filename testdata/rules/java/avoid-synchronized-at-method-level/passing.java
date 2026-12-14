class Locks {
  private final Object lock = new Object();

  void a() {
    synchronized (lock) {
    }
  }

  static void b() {
  }
}
