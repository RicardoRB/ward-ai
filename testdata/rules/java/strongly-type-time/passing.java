import java.time.Duration;

class Sample {
  private static final long TIMEOUT = 100;
  private static final long LIMIT = 5;

  Duration wait() {
    return Duration.ofMillis(TIMEOUT);
  }

  boolean over(long taken) {
    return taken > LIMIT + TIMEOUT || Duration.ofSeconds(TIMEOUT).isZero();
  }
}
