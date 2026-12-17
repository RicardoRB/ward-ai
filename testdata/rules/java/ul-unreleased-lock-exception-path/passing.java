class Sample {
  void run(java.util.concurrent.locks.Lock lock) {
    lock.lock();
    try {
      lock.hashCode();
    } finally {
      lock.unlock();
    }
  }
}

final class QuotedJavaUlUnreleasedLockExceptionPath {
  // void run(java.util.concurrent.locks.Lock lock) {
  private String quoted = "void run(java.util.concurrent.locks.Lock lock) {";
}
