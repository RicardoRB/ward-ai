package demo;

final class Latch {
  // wait(); outside a loop misses a spurious wakeup
  static final String TEXT = "wait();";

  private boolean ready;

  synchronized void await() throws InterruptedException {
    while (!ready) {
      wait();
    }
  }

  synchronized void open() {
    ready = true;
    notifyAll();
  }
}
