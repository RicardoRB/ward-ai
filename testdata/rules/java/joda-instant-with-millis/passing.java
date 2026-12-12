
import org.joda.time.DateTime;
import org.joda.time.Instant;

final class Instants {
  // instant.withMillis(5) is only a comment
  String text = "instant.withMillis(5)";

  Instant make(long millis) {
    return new Instant(millis);
  }

  DateTime moment(DateTime time, long millis) {
    return time.withMillis(millis);
  }
}
