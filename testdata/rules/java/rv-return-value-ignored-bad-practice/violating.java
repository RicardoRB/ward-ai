class Sample {
  void run(java.io.File file, java.util.concurrent.locks.Lock lock,
      java.util.concurrent.locks.ReentrantLock reentrant,
      java.util.concurrent.locks.ReentrantReadWriteLock rw) throws Exception {
    file.delete();
    lock.tryLock();
    reentrant.tryLock(5, java.util.concurrent.TimeUnit.SECONDS);
    rw.readLock().tryLock();
    rw.writeLock().tryLock();
  }
}
