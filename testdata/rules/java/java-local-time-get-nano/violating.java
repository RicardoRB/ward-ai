import java.time.LocalTime;

final class Reads {
  long read(LocalTime value) {
    return value.getNano();
  }
}
