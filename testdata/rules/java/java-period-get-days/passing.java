
import java.time.Period;

final class Reads {
  // value.getDays() is only a comment
  String text = "value.getDays()";

  long both(Period value) {
    return value.getMonths() * 1000L + value.getDays();
  }

  int other(Counter counter) {
    return counter.getDays();
  }
}

final class Counter {
  int getDays() {
    return 0;
  }
}
