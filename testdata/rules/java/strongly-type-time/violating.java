import java.time.Duration;

class Sample {
  private static final long TIMEOUT = 100;

  Duration wait() {
    return Duration.ofMillis(TIMEOUT);
  }
}
