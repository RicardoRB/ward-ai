import com.google.protobuf.Duration;

final class Reads {
  long read(Duration value) {
    return value.getNanos();
  }
}
