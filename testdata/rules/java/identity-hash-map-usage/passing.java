import java.util.HashMap;
import java.util.IdentityHashMap;
import java.util.Map;

final class Registry {
  private final IdentityHashMap<String, Integer> byName = new IdentityHashMap<>();
  private final Map<String, Integer> plain = new HashMap<>();
  // Map<String, String> note = new IdentityHashMap<>();
  private final String text = "Map<String, String> note = new IdentityHashMap<>();";

  int count() {
    IdentityHashMap<Object, String> seen = new IdentityHashMap<>();
    Map<Object, String> copy = new HashMap<>(seen);
    return seen.size() + copy.size();
  }
}
