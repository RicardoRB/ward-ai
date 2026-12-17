
import com.google.protobuf.Timestamp;

final class Reads {
  // value.getNanos() is only a comment
  String text = "value.getNanos()";

  long both(Timestamp value) {
    return value.getSeconds() * 1000L + value.getNanos();
  }

  int other(Counter counter) {
    return counter.getNanos();
  }
}

final class Counter {
  int getNanos() {
    return 0;
  }
}
