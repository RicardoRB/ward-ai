import java.util.Optional;

final class Reader {
  String read(Optional<String> o, Optional<String> p) {
    if (o.isPresent()) {
      return o.get();
    }
    if (!o.isPresent()) {
      return p.get();
    }
    if (o.isEmpty()) {
      return "none";
    }
    // if (!o.isPresent()) { return o.get(); }
    String text = "if (!o.isPresent()) { return o.get(); }";
    return text;
  }
}
