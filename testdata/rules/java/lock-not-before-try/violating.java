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
