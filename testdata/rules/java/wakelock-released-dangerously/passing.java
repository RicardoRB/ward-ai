class Sample {
  void work(WakeLock lock) {
    lock.acquire(1000);
    try {
      lock.release();
    } catch (RuntimeException e) {
      return;
    }
  }

  interface WakeLock {
    void acquire(long timeout);

    void release();
  }
}
