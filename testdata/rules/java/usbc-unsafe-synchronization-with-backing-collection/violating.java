import java.util.Collections;
import java.util.HashMap;
import java.util.Map;
import java.util.Set;

class Violating {
  public final Map<Integer, String> map = Collections.synchronizedMap(new HashMap<>());
  private final Set<Integer> view = map.keySet();
  private final Map<Integer, String> hidden = new HashMap<>();
  private final Map<Integer, String> shown = new HashMap<>();

  Map<Integer, String> shown() {
    return shown;
  }

  void direct() {
    synchronized (map.keySet()) {
    }
  }

  void viaField() {
    synchronized (view) {
    }
  }

  void viaLocal() {
    Set<String> names = shown.values();
    synchronized (names) {
    }
  }
}
