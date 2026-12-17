import java.util.Optional;

final class Names {
  int length(Optional<String> name) {
    return name.map(String::length).orElse(0);
  }

  int run() {
    return length(null);
  }
}
