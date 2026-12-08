final class Sample {
  java.util.concurrent.atomic.AtomicInteger count = new java.util.concurrent.atomic.AtomicInteger();
  void run() {
    count.incrementAndGet();
  }
}

final class Versioned {
  private volatile int version;
  private volatile int other;

  synchronized int increaseVersion() {
    return ++version;
  }

  void bump() {
    synchronized (this) {
      other++;
    }
  }
}
