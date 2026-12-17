import java.time.Instant;

final class Reads {
  long read(Instant value) {
    return value.getNano();
  }
}
