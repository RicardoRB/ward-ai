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

class Other {
  private java.util.Map<String, String> declared;
  private final java.util.Map<String, String> viaCall = load();
  private final java.util.Map<String, String> shared = new java.util.concurrent.ConcurrentHashMap<>();

  void run(java.util.List<String> names) {
    java.util.Map<String, String> single = java.util.Collections.singletonMap("a", "b");
    java.util.Map<String, String> wrapped = wrap(new java.util.HashMap<>());
    java.util.Map<String, String> plainLocal = new java.util.HashMap<>();
    java.util.Map<String, String> imported = new ConcurrentHashMap<>();
  }
}
