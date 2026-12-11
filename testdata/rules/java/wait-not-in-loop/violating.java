package demo;

final class Latch {
  private boolean ready;

  synchronized void await() throws InterruptedException {
    if (!ready) {
      wait();
    }
  }
}
