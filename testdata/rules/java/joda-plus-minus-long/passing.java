
import org.joda.time.DateTime;
import org.joda.time.Duration;
import org.joda.time.Period;

final class Shifts {
  // time.plus(5) is only a comment
  String text = "time.plus(5)";

  DateTime later(DateTime time, Duration amount) {
    return time.plus(amount);
  }

  DateTime next(DateTime time, int days) {
    return time.plus(Period.days(days));
  }
}
