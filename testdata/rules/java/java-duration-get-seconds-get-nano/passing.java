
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
}

final class Counter {
  int getNano() {
    return 0;
  }
}
