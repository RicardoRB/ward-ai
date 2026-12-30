final class Sample {
  volatile int count;
  void run() {
    count++;
  }
}

final class Unlocked {
  private volatile int version;

  int increaseVersion() {
    return ++version;
  }
}

final class Released {
  private final java.util.concurrent.locks.ReentrantReadWriteLock guard = new java.util.concurrent.locks.ReentrantReadWriteLock();
  private final java.util.concurrent.locks.ReentrantLock lock = new java.util.concurrent.locks.ReentrantLock();
  private volatile int version;

  void after() {
    lock.lock();
    lock.unlock();
    version++;
  }

  void shared() {
    guard.readLock().lock();
    try {
      version++;
    } finally {
      guard.readLock().unlock();
    }
  }
}
