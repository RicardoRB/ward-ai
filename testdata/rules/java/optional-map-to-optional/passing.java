import java.util.Optional;

class Names {
  Object flat(Optional<String> name) {
    return name.flatMap(value -> Optional.of(value.trim()));
  }

  Object plain(Optional<String> name) {
    return name.map(value -> value.trim());
  }
}

final class QuotedMap {
  // name.map(value -> Optional.of(value))
  private String quoted = "name.map(value -> Optional.of(value))";
}
