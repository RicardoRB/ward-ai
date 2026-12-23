
import java.time.Duration;

final class Reads {
  // value.getNano() is only a comment
  String text = "value.getNano()";

  long both(Duration value) {
    return value.getSeconds() * 1000L + value.getNano();
  }

  int other(Counter counter) {
    return counter.getNano();
  }

  int rest(Duration value) {
    return value.getNano() % 1_000_000;
  }

  long millis(Duration value) {
    return ((long) (value.getNano())) / 1_000_000;
  }
}

final class Counter {
  int getNano() {
    return 0;
  }
}
