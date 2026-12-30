import java.util.Map;
import java.util.Optional;

class Lookups {
  Object first(Map<String, String> names) {
    return names.values().stream().findFirst().map(value -> Optional.of(value));
  }
}
