package demo;

import java.time.Duration;

final class Waits {
  Duration a(Duration base) {
    return base.withNanos(5);
  }
}
