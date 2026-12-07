class Clock implements Runnable {
  private volatile long now;
  private int ticks;

  public void run() {
    now = System.nanoTime();
  }

  public long read() {
    return now;
  }
}

class GuardedClock implements Runnable {
  private final java.util.concurrent.locks.Lock guard = new java.util.concurrent.locks.ReentrantLock();
  private long now;

  public void run() {
    guard.lock();
    try {
      now = System.nanoTime();
    } finally {
      guard.unlock();
    }
  }

  public long read() {
    guard.lock();
    try {
      return now;
    } finally {
      guard.unlock();
    }
  }
}
