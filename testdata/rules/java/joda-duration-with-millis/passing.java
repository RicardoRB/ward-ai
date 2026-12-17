
import org.joda.time.DateTime;
import org.joda.time.Duration;

final class Durations {
  // duration.withMillis(5) is only a comment
  String text = "duration.withMillis(5)";

  Duration make(long millis) {
    return Duration.millis(millis);
  }

  DateTime moment(DateTime time, long millis) {
    return time.withMillis(millis);
  }
}
