class Sample {
  void work(WakeLock lock) {
    lock.acquire(1000);
    lock.release();
  }

  interface WakeLock {
    void acquire(long timeout);

    void release();
  }
}
