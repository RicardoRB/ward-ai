class Waiters {
  void a(Object lock) {
    lock.notifyAll();
  }
}

final class QuotedJavaUseNotifyAllInsteadOfNotify {
  // lock.notify();
  private String quoted = "lock.notify();";
}
