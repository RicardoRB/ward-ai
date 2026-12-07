import java.util.concurrent.atomic.AtomicInteger;

class Hits implements Runnable {
  private int hits;
  private final AtomicInteger total = new AtomicInteger();

  public synchronized void run() {
    hits++;
    total.incrementAndGet();
  }

  public synchronized int read() {
    return hits;
  }
}

class Plain {
  private int hits;

  void run() {
    hits++;
  }

  int read() {
    return hits;
  }
}

class Guarded implements Runnable {
  private final java.util.concurrent.locks.ReentrantLock guard =
      new java.util.concurrent.locks.ReentrantLock();
  private final java.util.concurrent.locks.ReentrantReadWriteLock rw =
      new java.util.concurrent.locks.ReentrantReadWriteLock();
  private int hits;
  private int misses;
  private int retries;

  public void run() {
    guard.lock();
    try {
      hits++;
    } finally {
      guard.unlock();
    }
  }

  public void miss() throws InterruptedException {
    this.guard.lockInterruptibly();
    misses++;
    this.guard.unlock();
  }

  public void retry() {
    if (guard.tryLock()) {
      try {
        retries++;
      } finally {
        guard.unlock();
      }
    }
  }

  public int read() {
    guard.lock();
    try {
      return hits + misses + retries;
    } finally {
      guard.unlock();
    }
  }

  public void viaReadWrite() {
    rw.writeLock().lock();
    try {
      hits++;
    } finally {
      rw.writeLock().unlock();
    }
  }
}
