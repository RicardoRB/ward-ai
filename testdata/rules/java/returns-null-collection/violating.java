import java.util.List;
import java.util.Map;

final class Lookup {
  List<String> names() {
    return null;
  }

  Map<String, String> all(boolean ready) {
    if (!ready) {
      return null;
    }
    return Map.of();
  }
}
