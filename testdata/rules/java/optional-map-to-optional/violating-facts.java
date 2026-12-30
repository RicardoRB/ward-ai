import java.util.Map;
import java.util.Optional;

class Lookups {
  Object first(Map<String, String> names) {
    return names.values().stream().findFirst().map(value -> Optional.of(value));
  }

  Object qualified(Map<String, String> names) {
    return names.values().stream()
        .findAny()
        .map(value -> java.util.Optional.ofNullable(value));
  }

  Object inferred(Optional<String> name) {
    var trimmed = name.filter(value -> !value.isEmpty());
    return trimmed.map(value -> Optional.of(value));
  }
}
