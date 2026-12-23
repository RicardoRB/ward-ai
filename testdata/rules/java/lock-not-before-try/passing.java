package demo;

import java.util.concurrent.locks.Lock;
import java.util.concurrent.locks.ReentrantLock;

final class Guarded {
  // lock.lock(); work();
  static final String TEXT = "lock.lock(); work();";

  private final Lock lock = new ReentrantLock();

  void run() {
    lock.lock();
    try {
      work();
    } finally {
      lock.unlock();
    }
  }

  void work() {}
}

final class Mine {
  void lock() {}

  void run(Mine other) {
    other.lock();
    other.lock();
  }
}

final class Inside {
  private final ReentrantLock lock = new ReentrantLock();
  private final java.util.concurrent.locks.ReadWriteLock both =
      new java.util.concurrent.locks.ReentrantReadWriteLock();

  int run() {
    try {
      lock.lock();
      return work();
    } finally {
      lock.unlock();
    }
  }

  int half() {
    try {
      this.both.readLock().lock();
      return work();
    } catch (IllegalStateException stopped) {
      return 0;
    } finally {
      work();
      this.both.readLock().unlock();
    }
  }

  int work() {
    return 1;
  }
}
