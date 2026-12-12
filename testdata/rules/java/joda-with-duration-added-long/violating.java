import org.joda.time.DateTime;
import org.joda.time.Duration;
import org.joda.time.Instant;

final class Additions {
  DateTime later(DateTime time, long amount) {
    return time.withDurationAdded(amount, 2);
  }

  Instant sooner(Instant instant, long amount) {
    return instant.withDurationAdded(amount, -1);
  }
}
