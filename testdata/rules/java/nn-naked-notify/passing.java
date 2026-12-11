class NakedOk {
  boolean ready;

  void good() {
    synchronized (this) {
      ready = true;
      notify();
    }
  }
}

final class QuotedJavaNnNakedNotify {
  // synchronized (this) {
  private String quoted = "synchronized (this) {";
}
