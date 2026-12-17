package demo;

import java.time.Duration;

final class Waits {
  // base.withSeconds(5) replaces the seconds
  static final String TEXT = "base.withSeconds(5)";

  Duration a(Duration base) {
    return base.plusSeconds(5);
  }
}
