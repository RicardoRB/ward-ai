class Violating {
  public final Object publicLock = new Object();
  protected Object protectedLock = new Object();
  final Object packageLock = new Object();
  private final Object exposedLock = new Object();
  private Object replaceableLock = new Object();

  Object getLock() {
    return exposedLock;
  }

  public void setLock(Object lock) {
    this.replaceableLock = lock;
  }

  void work() {
    synchronized (publicLock) {
    }
    synchronized (this.protectedLock) {
    }
    synchronized (packageLock) {
    }
    synchronized (exposedLock) {
    }
    synchronized (replaceableLock) {
    }
  }
}
