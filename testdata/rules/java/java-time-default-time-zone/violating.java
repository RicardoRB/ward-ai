package demo;

import java.time.LocalDate;
import java.time.LocalDateTime;

final class Clocks {
  LocalDate today() {
    return LocalDate.now();
  }

  LocalDateTime moment() {
    return LocalDateTime.now();
  }
}
