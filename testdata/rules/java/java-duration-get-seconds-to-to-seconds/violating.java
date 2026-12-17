import java.time.Duration;

final class Reads {
  long read(Duration value) {
    return value.getSeconds();
  }
}
