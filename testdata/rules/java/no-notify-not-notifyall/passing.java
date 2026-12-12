final class Sample {
  void run(Object lock, java.util.List<String> list, int n) throws Exception {
    synchronized (lock) {
      notifyAll();
    }
  }
}

final class QuotedJavaNoNotifyNotNotifyall {
  // notify();
  private String quoted = "notify();";
}
