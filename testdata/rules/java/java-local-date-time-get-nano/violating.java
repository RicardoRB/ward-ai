import java.time.LocalDateTime;

final class Reads {
  long read(LocalDateTime value) {
    return value.getNano();
  }
}
