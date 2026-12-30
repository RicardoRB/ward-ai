final class Sample {
  java.util.concurrent.atomic.AtomicInteger count = new java.util.concurrent.atomic.AtomicInteger();
  void run() {
    count.incrementAndGet();
  }
}

final class Versioned {
  private volatile int version;
  private volatile int other;

  synchronized int increaseVersion() {
    return ++version;
  }

  void bump() {
    synchronized (this) {
      other++;
    }
  }
}

final class Locked {
  private final java.util.concurrent.locks.ReentrantLock lock = new java.util.concurrent.locks.ReentrantLock();
  private volatile int version;

  void tried() {
    lock.lock();
    try {
      version++;
    } finally {
      lock.unlock();
    }
  }

  void plain() {
    this.lock.lock();
    version += 2;
    lock.unlock();
  }
}
