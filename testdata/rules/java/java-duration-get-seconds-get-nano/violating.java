import java.time.Duration;

final class Reads {
  long read(Duration value) {
    return value.getNano();
  }

  long divisor(Duration value) {
    return 1_000_000 / value.getNano();
  }

  long sum(Duration value) {
    return value.getNano() + 1;
  }

  long product(Duration value) {
    return value.getNano() * 2;
  }

  long added(Duration value) {
    return (value.getNano() + 1) % 1000;
  }
}
