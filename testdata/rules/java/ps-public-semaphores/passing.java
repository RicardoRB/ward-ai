class SemaphoresOk {
  private final Object lock = new Object();

  public void good() throws InterruptedException {
    synchronized (lock) {
      lock.wait();
    }
  }
}

final class QuotedJavaPsPublicSemaphores {
  // public synchronized void bad() throws InterruptedException {
  private String quoted = "public synchronized void bad() throws InterruptedException {";
}
