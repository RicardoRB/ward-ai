import java.util.ArrayList;
import java.util.List;
import java.util.Optional;

class Optionals {
  String first(Optional<String> value) {
    if (value.isPresent()) {
      return value.get();
    }
    if (!value.isEmpty()) {
      return value.get();
    }
    return Optional.of("x").get();
  }

  String refilled(List<String> preferred, List<String> all) {
    List<String> chosen = preferred;
    if (chosen.isEmpty()) {
      chosen = new ArrayList<>(all);
      if (chosen.isEmpty()) {
        return null;
      }
      return chosen.get(0);
    }
    return null;
  }

  String listIndex(List<String> items) {
    if (items.isEmpty()) {
      return items.get(0);
    }
    return "";
  }

  String reassigned(Optional<String> value, Optional<String> other) {
    if (value.isEmpty()) {
      value = other;
      return value.get();
    }
    return "";
  }

  Optional<String> cached = Optional.empty();

  String reassignedField(Optional<String> other) {
    if (cached.isEmpty()) {
      cached = other;
      return cached.get();
    }
    return "";
  }

  String notOptional(Box box) {
    if (box.isEmpty()) {
      return box.get();
    }
    return "";
  }

  static final class Box {
    boolean isEmpty() {
      return false;
    }

    String get() {
      return "";
    }
  }
}
