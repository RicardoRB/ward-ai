
import org.joda.time.DateTime;
import org.joda.time.Duration;

final class Additions {
  // time.withDurationAdded(5, 2) is only a comment
  String text = "time.withDurationAdded(5, 2)";

  DateTime later(DateTime time, Duration amount) {
    return time.withDurationAdded(amount, 2);
  }
}
