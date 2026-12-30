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

final class Ordered {
  private final java.util.concurrent.locks.ReentrantReadWriteLock rw = new java.util.concurrent.locks.ReentrantReadWriteLock();
  private final java.util.concurrent.locks.Lock shared = rw.readLock();
  private final java.util.concurrent.locks.ReentrantLock lock = new java.util.concurrent.locks.ReentrantLock();
  private volatile int version;

  void inFinally() {
    lock.lock();
    try {
    } finally {
      lock.unlock();
      version++;
    }
  }

  void early() {
    lock.lock();
    try {
      lock.unlock();
      version++;
    } finally {
    }
  }

  void local() {
    java.util.concurrent.locks.ReentrantLock mine = new java.util.concurrent.locks.ReentrantLock();
    mine.lock();
    version++;
    mine.unlock();
  }

  void stored() {
    shared.lock();
    version++;
    shared.unlock();
  }
}

final class Pretend {
  interface Marker {
    void lock();

    void unlock();
  }

  private Marker marker;
  private volatile int version;

  void marked() {
    marker.lock();
    version++;
    marker.unlock();
  }
}
