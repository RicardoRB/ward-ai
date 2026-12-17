import com.google.protobuf.Timestamp;

final class Reads {
  long read(Timestamp value) {
    return value.getNanos();
  }
}
