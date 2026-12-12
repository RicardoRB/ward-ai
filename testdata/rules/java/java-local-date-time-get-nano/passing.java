
import java.time.LocalDateTime;

final class Reads {
  // value.getNano() is only a comment
  String text = "value.getNano()";

  long both(LocalDateTime value) {
    return value.getSecond() * 1000L + value.getNano();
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
