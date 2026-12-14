import java.util.HashMap;
import java.util.Map;
import java.util.Set;

class Passing {
  private final Map<Integer, String> hidden = new HashMap<>();
  private final Set<Integer> hiddenView = hidden.keySet();
  public final Map<Integer, String> open = new HashMap<>();

  void viewOfPrivate() {
    synchronized (hiddenView) {
    }
    synchronized (hidden.keySet()) {
    }
  }

  void backing() {
    synchronized (open) {
    }
  }

  void parameter(Map<Integer, String> given) {
    synchronized (given.keySet()) {
    }
  }

  void shadowed() {
    Set<Integer> open = hidden.keySet();
    synchronized (open) {
    }
  }
}
