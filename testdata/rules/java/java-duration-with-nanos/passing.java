package demo;

import java.time.Duration;

final class Waits {
  // base.withNanos(5) replaces the nanos
  static final String TEXT = "base.withNanos(5)";

  Duration a(Duration base) {
    return base.plusNanos(5);
  }
}
