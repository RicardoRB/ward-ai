import java.util.Optional;

final class Reader {
  String read(Optional<String> o) {
    if (!o.isPresent()) {
      return o.get();
    }
    if (o.isEmpty()) {
      return o.orElseThrow();
    }
    return "";
  }
}
