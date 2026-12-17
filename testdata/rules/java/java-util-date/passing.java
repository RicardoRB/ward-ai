package demo;

import java.time.Instant;

final class Stamps {
  // new Date() is the old clock
  static final String TEXT = "new Date()";

  Instant now() {
    return Instant.now();
  }
}
