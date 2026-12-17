import java.util.Optional;

class Names {
  Object nested(Optional<String> name) {
    return name.map(value -> Optional.of(value.trim()));
  }

  Object nullable(Optional<String> name) {
    return name.map(value -> Optional.ofNullable(lookup(value)));
  }

  String lookup(String key) {
    return key;
  }
}
