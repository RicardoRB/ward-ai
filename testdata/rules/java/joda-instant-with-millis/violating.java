import org.joda.time.Instant;

final class Instants {
  Instant reset(Instant instant, long millis) {
    return instant.withMillis(millis);
  }
}
