import java.util.Map;
import java.util.concurrent.ConcurrentMap;

class Sample {
  private ConcurrentMap<String, Integer> counts = new java.util.concurrent.ConcurrentHashMap<>();
  private java.util.HashMap<String, Integer> plain = new java.util.HashMap<>();

  void run(Map<String, String> parameter) {
    // Map<String, String> hidden = null;
    String text = "Map<String, String> hidden = null;";
  }
}
