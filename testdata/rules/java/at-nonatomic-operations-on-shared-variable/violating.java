class Hits implements Runnable {
  private int hits;

  public void run() {
    hits++;
  }

  public int read() {
    return hits;
  }
}

class Late implements Runnable {
  private final java.util.concurrent.locks.ReentrantLock guard =
      new java.util.concurrent.locks.ReentrantLock();
  private int hits;

  public void run() {
    guard.lock();
    try {
      hits++;
    } finally {
      guard.unlock();
    }
    hits++;
  }

  public int read() {
    return hits;
  }
}
