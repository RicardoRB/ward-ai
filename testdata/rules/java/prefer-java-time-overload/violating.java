final class Waits {
  void pause() throws InterruptedException {
    Thread.sleep(500);
  }

  void wait(Thread worker) throws InterruptedException {
    worker.join(1000);
  }
}
