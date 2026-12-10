class Sample {
  boolean run(java.io.File file, java.util.concurrent.locks.Lock lock,
      java.util.concurrent.locks.ReentrantLock reentrant) throws Exception {
    Object r = file.delete();
    boolean held = lock.tryLock();
    if (reentrant.tryLock(5, java.util.concurrent.TimeUnit.SECONDS)) {
      reentrant.unlock();
    }
    return lock.tryLock();
  }
}
