import org.joda.time.DateTime;
import org.joda.time.Duration;

final class Shifts {
  DateTime later(DateTime time, long amount) {
    return time.plus(amount);
  }

  Duration shorter(Duration duration, long amount) {
    return duration.minus(amount);
  }
}
