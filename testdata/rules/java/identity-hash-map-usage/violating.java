import java.util.IdentityHashMap;
import java.util.Map;

final class Registry {
  private final Map<String, Integer> byName = new IdentityHashMap<>();

  int count() {
    Map<Object, String> seen = new IdentityHashMap<>();
    return seen.size();
  }
}
