import java.time.Duration;

final class Waits {
  void pause() throws InterruptedException {
    Thread.sleep(Duration.ofMillis(500));
  }

  void wait(Thread worker) throws InterruptedException {
    worker.join(Duration.ofSeconds(1));
  }

  void own(Clock clock) {
    clock.sleep(500);
  }

  static final class Clock {
    void sleep(long millis) {}
  }
}
