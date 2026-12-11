package demo;

import java.time.Clock;
import java.time.LocalDate;
import java.time.ZoneId;

final class Clocks {
  // LocalDate.now() reads the default zone
  static final String TEXT = "LocalDate.now()";

  LocalDate today(Clock clock) {
    return LocalDate.now(clock);
  }

  LocalDate paris() {
    return LocalDate.now(ZoneId.of("Europe/Paris"));
  }
}
