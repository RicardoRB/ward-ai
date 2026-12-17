class Passing {
  private final Object lock = new Object();
  private static final Object STATIC_LOCK = new Object();
  private final Object hidden = new Object();
  public final Object other = new Object();

  private Object privateGetter() {
    return hidden;
  }

  void work(Object other) {
    synchronized (lock) {
    }
    synchronized (STATIC_LOCK) {
    }
    synchronized (hidden) {
    }
    synchronized (other) {
    }
    synchronized (this) {
    }
    synchronized (Passing.class) {
    }
  }

  class Inner {
    void run() {
      synchronized (lock) {
      }
    }
  }
}
