import java.util.Optional;

final class Names {
  int length(Optional<String> name) {
    return name.map(String::length).orElse(0);
  }

  int run() {
    return length(null);
  }
}

final class Choices {
  int pick(@Nullable Optional<String> first, Optional<String> second) {
    return 0;
  }

  int run() {
    return pick(null, null);
  }
}
