
import java.util.Optional;

final class Names {
  int length(Optional<String> name) {
    return name.map(String::length).orElse(0);
  }

  int run(String raw) {
    return length(Optional.empty()) + length(Optional.ofNullable(raw)) + plain(null);
  }

  int plain(String value) {
    return value == null ? 0 : 1;
  }

  // length(null) is only a comment
  String text = "length(null)";
}

final class Lenient {
  int length(@Nullable Optional<String> name) {
    return name == null ? 0 : 1;
  }

  int run() {
    return length(null);
  }
}
