
import java.time.Duration;

final class Reads {
  // value.getSeconds() is only a comment
  String text = "value.getSeconds()";

  long both(Duration value) {
    return value.getNano() * 1000L + value.getSeconds();
  }

  int other(Counter counter) {
    return counter.getSeconds();
  }
}

final class Counter {
  int getSeconds() {
    return 0;
  }
}
