import java.time.Instant;

class Violating {
  static final long STARTED = System.currentTimeMillis();
  private static final Instant BOOT = Instant.now();
  static long mark = System.nanoTime() + 1;
}
