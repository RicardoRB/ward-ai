class Passing {
  private final Object lock = new Object();
  private Object swap = new Object();

  void run(Object swap) {
    synchronized (swap) {
      work();
    }
    synchronized (lock) {
      work();
    }
    synchronized (this) {
      work();
    }
    synchronized (Passing.class) {
      work();
    }
  }

  void local() {
    Object swap = new Object();
    synchronized (swap) {
      work();
    }
  }

  Object view() {
    return new Object() {
      void inner() {
        synchronized (swap) {
          work();
        }
      }
    };
  }

  void work() {}

  // synchronized (swap) { work(); }
  String note = "synchronized (swap) { work(); }";
}
