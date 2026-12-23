package demo;

import java.util.concurrent.locks.ReentrantLock;

final class Guarded {
  private final ReentrantLock lock = new ReentrantLock();

  void run() {
    lock.lock();
    work();
    lock.unlock();
  }

  void work() {}
}

final class Between {
  private final ReentrantLock lock = new ReentrantLock();
  private final ReentrantLock other = new ReentrantLock();

  void workFirst() {
    try {
      work();
      lock.lock();
      work();
    } finally {
      lock.unlock();
    }
  }

  void otherLock() {
    try {
      lock.lock();
      work();
    } finally {
      other.unlock();
    }
  }

  void neverReleased() {
    try {
      lock.lock();
      work();
    } catch (IllegalStateException stopped) {
      lock.unlock();
    }
  }

  void changing() {
    try {
      pick().lock();
      work();
    } finally {
      pick().unlock();
    }
  }

  void before() {
    lock.lock();
    work();
    try {
      work();
    } finally {
      lock.unlock();
    }
  }

  ReentrantLock pick() {
    return lock;
  }

  void work() {}
}
