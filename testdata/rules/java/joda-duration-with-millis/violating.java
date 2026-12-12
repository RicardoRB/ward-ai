import org.joda.time.Duration;

final class Durations {
  Duration reset(Duration duration, long millis) {
    return duration.withMillis(millis);
  }
}
